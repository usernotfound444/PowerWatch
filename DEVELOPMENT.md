# Development

Use Node.js 22 or later, Rust stable, the MSVC x64 toolchain and the Windows SDK. Install the Visual Studio C++ build tools with the Windows desktop workload. WebView2 is required to run the app.

```powershell
npm ci
npm run tauri -- dev
```

The standard release command is `npm run tauri -- build --target x86_64-pc-windows-msvc`. Run `./scripts/collect-release.ps1` after packaging to collect the installer and checksum in the ignored artifacts directory.

The optional `scripts/local-build.ps1` supports check, test, clippy, fmt, build and dev. If an existing compatible portable MSVC SDK is available, set POWERWATCH_TOOLCHAIN_ROOT to its root. The script reads the toolchain in place and keeps build output in this project.

The committed icons can be regenerated with Python and Pillow using `python scripts/make-icons.py`. Hardware measurements are never required for unit tests.
