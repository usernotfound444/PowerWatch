# PowerWatch

Understand your hardware. Control your power.

PowerWatch is an offline-first Windows 11 x64 desktop monitor by B D Chandan Behera. It records local hardware readings, explains available measurements, and offers evidence-based suggestions. It is free and requires no account.

![PowerWatch live system overview on Windows 11](docs/screenshots/overview.png)

## Install

Download the Windows x64 setup executable and SHA256SUMS.txt from the [GitHub releases page](https://github.com/usernotfound444/PowerWatch/releases). Verify the checksum in PowerShell with `Get-FileHash -Algorithm SHA256 .\PowerWatch_1.0.0_x64-setup.exe`. Run the installer for the current user. Windows may display SmartScreen for an unsigned installer.

## Use

Open Overview for live readings. Use the sidebar to inspect battery, power, CPU, GPU, memory, storage and temperatures. Diagnostics explains observations and limitations. History includes charging sessions, supported sleep events and monitoring gaps. Reports export locally as HTML, JSON or CSV.

Background monitoring is off by default. Enable it in Settings to keep monitoring after closing the main window. The tray menu opens, pauses, resumes or exits PowerWatch. The optional overlay is draggable and can be disabled in Settings.

GPU polling on battery is off by default. A charging reminder is a notification and cannot change charging firmware. Availability depends on the device and its drivers.

## Develop

Install Node.js, Rust stable with the Windows MSVC target, Visual Studio C++ Build Tools and the Windows SDK. Run

```powershell
npm ci
npm run tauri -- dev
```

For verification and packaging see [DEVELOPMENT.md](DEVELOPMENT.md) and [TESTING.md](TESTING.md).

## Documentation

- [Architecture](ARCHITECTURE.md)
- [Hardware compatibility](HARDWARE_COMPATIBILITY.md)
- [Sensor methodology](SENSOR_METHODOLOGY.md)
- [Battery engine](BATTERY_ENGINE.md)
- [Power measurements](POWER_MEASUREMENTS.md)
- [Database](DATABASE.md)
- [User guide](USER_GUIDE.md)
- [Security](SECURITY.md) and [privacy](PRIVACY.md)
- [Build status](BUILD_STATUS.md) and [changelog](CHANGELOG.md)
