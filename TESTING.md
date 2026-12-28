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
