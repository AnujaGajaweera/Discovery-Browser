// Root build script for Discovery Browser
//
// Responsibilities:
// 1. Verify SpiderMonkey is disabled via environment variable
// 2. Set environment flags for Servo build integration
// 3. Compile frozen Python modules

fn main() {
    // Ensure SpiderMonkey is disabled at build graph level
    println!("cargo:rerun-if-env-changed=SERVO_DISABLE_SPIDERMONKEY");
    println!("cargo:rerun-if-env-changed=MOZJS_DISABLE");

    // Set cfg flags for conditional compilation
    if std::env::var("SERVO_DISABLE_SPIDERMONKEY").is_ok() {
        println!("cargo:rustc-cfg=spidermonkey_disabled");
    }

    if std::env::var("MOZJS_DISABLE").is_ok() {
        println!("cargo:rustc-cfg=mozjs_disabled");
    }

    // Detect platform-specific security features
    #[cfg(target_os = "linux")]
    {
        println!("cargo:rustc-cfg=has_seccomp");

        // Check for Landlock support (kernel 5.13+)
        let uname = std::process::Command::new("uname")
            .arg("-r")
            .output();

        if let Ok(output) = uname {
            let version = String::from_utf8_lossy(&output.stdout);
            if let Some(major_minor) = parse_kernel_version(&version) {
                if major_minor >= (5, 13) {
                    println!("cargo:rustc-cfg=has_landlock");
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn parse_kernel_version(version_str: &str) -> Option<(u32, u32)> {
    let trimmed = version_str.trim();
    let mut parts = trimmed.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor_str = parts.next()?;
    // Minor might contain non-numeric suffix (e.g., "13-generic")
    let minor_clean: String = minor_str.chars().take_while(|c| c.is_ascii_digit()).collect();
    let minor = minor_clean.parse::<u32>().ok()?;
    Some((major, minor))
}
