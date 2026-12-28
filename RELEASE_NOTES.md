# PowerWatch 1.0.0

The first Windows 11 x64 release provides local battery, CPU, GPU, memory, storage, thermal and power monitoring. It includes history, charging sessions, diagnostics, alerts, reports, monitoring profiles, a tray and an optional overlay.

## Installation

Download the x64 setup executable and SHA256SUMS.txt. Verify the executable with `Get-FileHash -Algorithm SHA256` before running it. The installer is unsigned and Windows may display SmartScreen. WebView2 is required and the installer can download its bootstrapper if needed.

## Measurement notes

Battery capacities and cycle counts depend on firmware. NVIDIA temperature and power require opt-in NVML polling. CPU package temperature and power, motherboard sensors and wall power are unavailable. Battery discharge and physical charging transitions have not been verified on the test laptop. Runtime estimates require valid discharge samples.

See BUILD_STATUS.md for the hardware verification and benchmark results. Reports and history remain local by default.
