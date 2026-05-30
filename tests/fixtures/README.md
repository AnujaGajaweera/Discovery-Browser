# Discovery Browser — Test Fixtures

This directory contains HTML test pages used in Discovery's integration and
end-to-end test suite. All pages are **zero-JavaScript** — they use only
`<script type="py">` blocks and the PyScript API.

## Structure

```
tests/
├── fixtures/
│   └── sites/                  ← HTML pages for E2E tests
│       ├── hello_world.html    ← Basic PyScript sanity check
│       ├── fetch_api.html      ← Async fetch() via IPC network layer
│       ├── dom_mutations.html  ← DOM bridge: innerHTML, classList, style
│       ├── security_sandbox.html ← Import sandbox verification
│       ├── pyscript_compat.html  ← Full PyScript API surface test
│       └── js_blocking.html    ← JavaScript blocking verification
└── integration_tests.rs        ← Root integration test file (legacy)
```

## Running E2E Tests

```sh
# Run all integration tests (cross-crate, no browser required)
cargo test -p discovery-tests

# Run a specific test
cargo test -p discovery-tests test_csp_blocks_javascript_mimes

# Run with output
cargo test -p discovery-tests -- --nocapture
```

## Page Fixture Conventions

Every test fixture must:

1. **Use zero JavaScript** — `<script type="py">` only
2. **Render a visible pass/fail result** — so manual inspection works
3. **Not depend on network access** — or mock it with a local server
4. **Be self-contained** — no external CSS/font imports required for pass

## Adding a New Fixture

1. Create `tests/fixtures/sites/my_feature.html`
2. Write the test scenario using PyScript
3. Add a corresponding integration test in
   `crates/discovery-tests/tests/integration_tests.rs` that:
   - Loads the fixture HTML as a string
   - Calls `script_loader::extract_scripts()` 
   - Verifies the Python scripts contain the expected code
   - Optionally runs the scripts via `TabPythonRuntime`
4. Run `cargo test -p discovery-tests` to verify

## Page Fixture Template

```html
<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="utf-8">
    <title>Discovery Test — My Feature</title>
</head>
<body>
    <h1>My Feature Test</h1>
    <div id="result">Running...</div>

    <script type="py">
from pyscript import display, HTML, document

# Test logic here
passed = True  # Replace with actual assertions

if passed:
    document.querySelector("#result").innerHTML = "✅ PASS"
else:
    document.querySelector("#result").innerHTML = "❌ FAIL"
    </script>
</body>
</html>
```
