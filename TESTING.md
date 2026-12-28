# Testing

Run these checks from the project root on Windows

```powershell
npm ci
npm run lint
npm test
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
npm run tauri -- build --target x86_64-pc-windows-msvc
```

Rust tests use synthetic readings and temporary databases. They cover capacity, runtime, integration, counter resets, process identity, charging transitions, alert cooldowns, migrations, backup and privacy. Frontend tests cover formatting, sorting and calculations.

Windows CI builds and packages the application. CI cannot verify physical battery, GPU or thermal sensors. On a device, compare charge status with Windows Settings, CPU and memory with Task Manager, and NVIDIA readings with the installed vendor tools where supported. Record unavailable sensors and avoid stress tests or deep discharge.

See [BUILD_STATUS.md](BUILD_STATUS.md) for observed results.

## Windows QA

After building, `./scripts/windows-qa.ps1 -Seconds 60` measures an isolated active and paused instance. Add `-VerifyUi` to invoke navigation and request a test notification. Add `-ScreenshotPath` with an absolute path to capture the foreground client area.

After collecting the release artifacts, `./scripts/installer-qa.ps1` tests a current-user installation and uninstall in a fresh project directory. It skips the test if PowerWatch is already installed or running.

The optional physical hardware probe can be run with `cargo test --manifest-path src-tauri/Cargo.toml --locked inspect_local_hardware -- --ignored --nocapture`. It may wake an NVIDIA GPU. Use a normal unplug and charging session for physical transition tests when convenient.
