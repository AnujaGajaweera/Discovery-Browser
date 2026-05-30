//! Discovery Task Scheduler — cooperative runtime for Python tasks, microtasks, and rendering.
//!
//! Replaces the JavaScript event loop with a Python-native equivalent.
//! All task execution is single-threaded within the content process,
//! matching the HTML specification's event loop model.
//!
//! # Priority Order
//!
//! 1. Input tasks (highest priority — keeps UI responsive)
//! 2. Microtasks (coroutine continuations, DOM observer callbacks)
//! 3. Macro tasks (timers, fetch callbacks, IPC messages)
//! 4. Render tasks (layout, paint, composite)
//! 5. Idle tasks (lowest priority — runs in remaining frame budget)

use discovery_error::{DiscoveryError, PythonError};
use discovery_ipc::{ContentToBrowser, TimerHandle};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Maximum wall-clock time a synchronous Python task may run before the
/// watchdog fires and cancels it (one frame budget: 16ms at 60fps).
const TASK_WATCHDOG_MS: u64 = 16;

/// Target frame rate in frames per second.
const TARGET_FPS: u64 = 60;

/// Duration of one frame at the target frame rate.
const FRAME_DURATION: Duration = Duration::from_micros(1_000_000 / TARGET_FPS);

/// Amount of time to reserve for layout + paint before the frame deadline.
const RENDER_MARGIN: Duration = Duration::from_millis(5);

// ── Task Types ──────────────────────────────────────────────────────────────

/// Priority tier for a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskPriority {
    /// User input events — always processed first.
    Input = 0,
    /// Coroutine resume, DOM observer callbacks.
    Microtask = 1,
    /// Timer callbacks, fetch responses, IPC messages.
    Macro = 2,
    /// Rendering pipeline — layout, paint, composite.
    Render = 3,
    /// Low-priority background work.
    Idle = 4,
}

/// A unique handle for a scheduled task (for cancellation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TaskHandle(pub u64);

/// What a task is waiting on (for async task suspension).
#[derive(Debug, Clone)]
pub enum WaitingFor {
    /// Waiting for a network request to complete.
    Network { request_id: u64, task: TaskHandle },
    /// Waiting for a timer to fire.
    Timer { handle: TimerHandle, task: TaskHandle },
    /// Waiting for a permission response.
    Permission { task: TaskHandle },
    /// Waiting for a storage operation.
    Storage { task: TaskHandle },
}

/// A schedulable unit of work.
pub struct Task {
    pub handle: TaskHandle,
    pub priority: TaskPriority,
    pub label: String,
    pub created_at: Instant,
    /// The Python callable or coroutine name (for logging/devtools).
    pub python_callable: String,
    pub cancelled: bool,
}

impl Task {
    pub fn new(handle: TaskHandle, priority: TaskPriority, label: impl Into<String>, callable: impl Into<String>) -> Self {
        Self {
            handle,
            priority,
            label: label.into(),
            created_at: Instant::now(),
            python_callable: callable.into(),
            cancelled: false,
        }
    }
}

impl std::fmt::Debug for Task {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Task")
            .field("handle", &self.handle)
            .field("priority", &self.priority)
            .field("label", &self.label)
            .field("cancelled", &self.cancelled)
            .finish()
    }
}

// ── Scheduler ───────────────────────────────────────────────────────────────

/// Statistics for one scheduler tick.
#[derive(Debug, Default, Clone)]
pub struct TickStats {
    pub input_tasks_run: u32,
    pub microtasks_run: u32,
    pub macro_tasks_run: u32,
    pub idle_tasks_run: u32,
    pub frame_rendered: bool,
    pub tasks_cancelled: u32,
    pub tick_duration_us: u64,
}

/// The Discovery scheduler — drives the content process event loop.
///
/// Single-threaded. One scheduler per content process.
/// All Python execution happens on the thread that calls `tick()`.
pub struct DiscoveryScheduler {
    /// Queue of user input tasks (highest priority).
    input_queue: VecDeque<Task>,
    /// Queue of microtasks (coroutine continuations).
    micro_queue: VecDeque<Task>,
    /// Queue of macro tasks (timers, IPC messages).
    macro_queue: VecDeque<Task>,
    /// Queue of idle tasks (background work).
    idle_queue: VecDeque<Task>,
    /// Tasks suspended waiting for an async result.
    waiting: Vec<WaitingFor>,
    /// Next task handle ID.
    next_handle: u64,
    /// When the last frame was rendered.
    last_frame_at: Instant,
    /// Total frames rendered.
    frame_count: u64,
    /// Total tasks executed.
    total_tasks: u64,
    /// Whether the scheduler is running.
    running: bool,
}

impl DiscoveryScheduler {
    /// Create a new scheduler.
    pub fn new() -> Self {
        Self {
            input_queue: VecDeque::new(),
            micro_queue: VecDeque::new(),
            macro_queue: VecDeque::new(),
            idle_queue: VecDeque::new(),
            waiting: Vec::new(),
            next_handle: 1,
            last_frame_at: Instant::now(),
            frame_count: 0,
            total_tasks: 0,
            running: false,
        }
    }

    /// Allocate a new unique task handle.
    pub fn next_handle(&mut self) -> TaskHandle {
        let h = TaskHandle(self.next_handle);
        self.next_handle += 1;
        h
    }

    /// Schedule a task with the given priority.
    pub fn schedule(&mut self, task: Task) {
        tracing::debug!(
            "Scheduling task {:?} [{}] priority={:?}",
            task.handle,
            task.label,
            task.priority
        );

        match task.priority {
            TaskPriority::Input    => self.input_queue.push_back(task),
            TaskPriority::Microtask => self.micro_queue.push_back(task),
            TaskPriority::Macro    => self.macro_queue.push_back(task),
            TaskPriority::Render   => {} // Render is implicit in the tick loop
            TaskPriority::Idle     => self.idle_queue.push_back(task),
        }
    }

    /// Schedule a user input event (e.g. click, keydown).
    pub fn schedule_input(&mut self, callable: impl Into<String>, label: impl Into<String>) -> TaskHandle {
        let handle = self.next_handle();
        let task = Task::new(handle, TaskPriority::Input, label, callable);
        self.schedule(task);
        handle
    }

    /// Schedule a microtask (coroutine continuation).
    pub fn schedule_microtask(&mut self, callable: impl Into<String>, label: impl Into<String>) -> TaskHandle {
        let handle = self.next_handle();
        let task = Task::new(handle, TaskPriority::Microtask, label, callable);
        self.schedule(task);
        handle
    }

    /// Schedule a macro task (timer, fetch callback, IPC message).
    pub fn schedule_macro(&mut self, callable: impl Into<String>, label: impl Into<String>) -> TaskHandle {
        let handle = self.next_handle();
        let task = Task::new(handle, TaskPriority::Macro, label, callable);
        self.schedule(task);
        handle
    }

    /// Cancel a pending task by handle.
    pub fn cancel(&mut self, handle: TaskHandle) {
        let queues = [
            &mut self.input_queue,
            &mut self.micro_queue,
            &mut self.macro_queue,
            &mut self.idle_queue,
        ];
        for queue in queues {
            for task in queue.iter_mut() {
                if task.handle == handle {
                    task.cancelled = true;
                    tracing::debug!("Cancelled task {:?} [{}]", handle, task.label);
                    return;
                }
            }
        }
    }

    /// Cancel all pending tasks (called on navigation).
    pub fn cancel_all(&mut self) -> u32 {
        let mut count = 0u32;
        for queue in [
            &mut self.input_queue,
            &mut self.micro_queue,
            &mut self.macro_queue,
            &mut self.idle_queue,
        ] {
            for task in queue.iter_mut() {
                if !task.cancelled {
                    task.cancelled = true;
                    count += 1;
                }
            }
        }
        self.waiting.clear();
        tracing::info!("Scheduler: cancelled {} pending tasks on navigation", count);
        count
    }

    /// Notify the scheduler that a network request has completed.
    /// Resumes the suspended task as a microtask.
    pub fn on_network_response(&mut self, request_id: u64) {
        let idx = self.waiting.iter().position(|w| {
            matches!(w, WaitingFor::Network { request_id: id, .. } if *id == request_id)
        });

        if let Some(idx) = idx {
            let waiting = self.waiting.remove(idx);
            if let WaitingFor::Network { task, .. } = waiting {
                self.schedule_microtask(
                    format!("resume_network_{}", request_id),
                    format!("network_response_resume:{:?}", task),
                );
                tracing::debug!("Resumed task {:?} for network request {}", task, request_id);
            }
        }
    }

    /// Notify the scheduler that a timer has fired.
    pub fn on_timer_fired(&mut self, timer: TimerHandle) {
        self.schedule_macro(
            format!("timer_callback_{}", timer.0),
            format!("timer:{}", timer.0),
        );
    }

    /// Run one scheduler tick.
    ///
    /// Processes queues in priority order, renders a frame if due,
    /// and runs idle tasks in the remaining time budget.
    ///
    /// Returns stats for this tick (used by DevTools performance panel).
    pub fn tick(&mut self) -> TickStats {
        let tick_start = Instant::now();
        let mut stats = TickStats::default();

        self.running = true;

        // ── 1. Drain all input tasks ──────────────────────────────────────
        while let Some(task) = self.input_queue.pop_front() {
            if !task.cancelled {
                self.execute_task(&task);
                stats.input_tasks_run += 1;
                self.total_tasks += 1;
                // Flush microtasks after every input task
                let micro_count = self.flush_microtasks();
                stats.microtasks_run += micro_count;
            }
        }

        // ── 2. One macro task ─────────────────────────────────────────────
        if let Some(task) = self.macro_queue.pop_front() {
            if !task.cancelled {
                self.execute_task(&task);
                stats.macro_tasks_run += 1;
                self.total_tasks += 1;
                let micro_count = self.flush_microtasks();
                stats.microtasks_run += micro_count;
            }
        }

        // ── 3. Render if frame budget allows ─────────────────────────────
        let elapsed = self.last_frame_at.elapsed();
        if elapsed >= FRAME_DURATION {
            self.render_frame();
            self.last_frame_at = Instant::now();
            self.frame_count += 1;
            stats.frame_rendered = true;
        }

        // ── 4. Idle tasks in remaining frame budget ───────────────────────
        let next_frame = self.last_frame_at + FRAME_DURATION;
        let deadline = next_frame.checked_sub(RENDER_MARGIN).unwrap_or(next_frame);

        while Instant::now() < deadline {
            if let Some(task) = self.idle_queue.pop_front() {
                if !task.cancelled {
                    self.execute_task(&task);
                    stats.idle_tasks_run += 1;
                    self.total_tasks += 1;
                }
            } else {
                break;
            }
        }

        stats.tick_duration_us = tick_start.elapsed().as_micros() as u64;
        stats
    }

    /// Flush the entire microtask queue.
    fn flush_microtasks(&mut self) -> u32 {
        let mut count = 0u32;
        // Process microtasks until the queue is empty.
        // Note: microtasks can enqueue more microtasks (spec-compliant).
        loop {
            match self.micro_queue.pop_front() {
                Some(task) if !task.cancelled => {
                    self.execute_task(&task);
                    count += 1;
                    self.total_tasks += 1;
                }
                Some(_) => {} // Cancelled, skip
                None => break,
            }
        }
        count
    }

    /// Execute a single task.
    ///
    /// In production this calls into RustPython to invoke the Python callable.
    /// The watchdog timer is started before execution and cancelled after.
    fn execute_task(&self, task: &Task) {
        let start = Instant::now();

        tracing::debug!(
            "Executing task {:?} [{}] callable={}",
            task.handle,
            task.label,
            task.python_callable
        );

        // In production:
        // 1. Locate the Python callable in the VM by name
        // 2. Start the watchdog timer
        // 3. Call vm.invoke_callable(callable, args)
        // 4. If watchdog fires → PythonError::ExecutionTimeout
        // 5. Cancel watchdog
        // 6. Collect DOM mutations from DomMutationBatch

        let elapsed = start.elapsed();
        if elapsed > Duration::from_millis(TASK_WATCHDOG_MS) {
            tracing::warn!(
                "Task {:?} [{}] exceeded watchdog ({:?} > {}ms)",
                task.handle,
                task.label,
                elapsed,
                TASK_WATCHDOG_MS
            );
        }
    }

    /// Render one frame (layout + paint + composite).
    fn render_frame(&self) {
        tracing::debug!("Render frame #{}", self.frame_count + 1);
        // In production:
        // 1. flush_dom_mutations() → Servo layout invalidation
        // 2. servo.layout()
        // 3. webrender.paint()
        // 4. webrender.composite()
        // 5. swap_buffers() at vsync
    }

    /// Returns the total number of tasks executed.
    pub fn total_tasks(&self) -> u64 {
        self.total_tasks
    }

    /// Returns the total number of frames rendered.
    pub fn frame_count(&self) -> u64 {
        self.frame_count
    }

    /// Returns the number of tasks currently pending in all queues.
    pub fn pending_count(&self) -> usize {
        self.input_queue.len()
            + self.micro_queue.len()
            + self.macro_queue.len()
            + self.idle_queue.len()
    }

    /// Returns the number of tasks suspended waiting for async results.
    pub fn waiting_count(&self) -> usize {
        self.waiting.len()
    }

    /// Suspend a task, recording what it is waiting for.
    pub fn suspend(&mut self, waiting: WaitingFor) {
        self.waiting.push(waiting);
    }
}

impl Default for DiscoveryScheduler {
    fn default() -> Self {
        Self::new()
    }
}

// ── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scheduler_new() {
        let sched = DiscoveryScheduler::new();
        assert_eq!(sched.pending_count(), 0);
        assert_eq!(sched.total_tasks(), 0);
        assert_eq!(sched.frame_count(), 0);
    }

    #[test]
    fn test_schedule_and_cancel() {
        let mut sched = DiscoveryScheduler::new();
        let h = sched.schedule_input("on_click", "click:#btn");
        assert_eq!(sched.pending_count(), 1);
        sched.cancel(h);
        // Task is marked cancelled but still in queue until tick processes it
        assert_eq!(sched.pending_count(), 1);
    }

    #[test]
    fn test_cancel_all() {
        let mut sched = DiscoveryScheduler::new();
        sched.schedule_input("h1", "click");
        sched.schedule_macro("h2", "timer");
        sched.schedule_micro("h3", "resume");
        assert_eq!(sched.pending_count(), 3);
        let cancelled = sched.cancel_all();
        assert_eq!(cancelled, 3);
    }

    #[test]
    fn test_handle_uniqueness() {
        let mut sched = DiscoveryScheduler::new();
        let h1 = sched.next_handle();
        let h2 = sched.next_handle();
        let h3 = sched.next_handle();
        assert_ne!(h1, h2);
        assert_ne!(h2, h3);
        assert_ne!(h1, h3);
    }

    #[test]
    fn test_tick_runs_input_first() {
        let mut sched = DiscoveryScheduler::new();
        // Schedule in reverse priority order
        sched.schedule_macro("macro_task", "timer:1");
        sched.schedule_input("input_task", "click:#btn");
        // The tick should run the input task (and drain input queue before macro)
        let stats = sched.tick();
        assert!(stats.input_tasks_run >= 1);
    }

    #[test]
    fn test_network_response_resumes_task() {
        let mut sched = DiscoveryScheduler::new();
        let handle = TaskHandle(42);
        sched.suspend(WaitingFor::Network { request_id: 7, task: handle });
        assert_eq!(sched.waiting_count(), 1);
        sched.on_network_response(7);
        assert_eq!(sched.waiting_count(), 0);
        // A microtask should have been enqueued to resume
        assert!(sched.micro_queue.len() >= 1);
    }

    #[test]
    fn test_timer_fires_macro_task() {
        let mut sched = DiscoveryScheduler::new();
        assert_eq!(sched.macro_queue.len(), 0);
        sched.on_timer_fired(TimerHandle(5));
        assert_eq!(sched.macro_queue.len(), 1);
    }
}

// Allow calling schedule_micro in tests (private helper exposed for tests only)
impl DiscoveryScheduler {
    #[cfg(test)]
    fn schedule_micro(&mut self, callable: impl Into<String>, label: impl Into<String>) -> TaskHandle {
        self.schedule_microtask(callable, label)
    }
}
