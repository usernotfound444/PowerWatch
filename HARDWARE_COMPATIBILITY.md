# Hardware compatibility

Windows 11 x64 is the target. The application supports desktops without batteries. Drivers and permissions determine which measurements appear.

| Measurement | Source | Availability |
| --- | --- | --- |
| Charge and AC status | GetSystemPowerStatus | Windows power subsystem |
| Capacity, rate, voltage, cycles, chemistry | Battery class IOCTLs | Firmware and driver dependent |
| CPU and processes | GetSystemTimes and sysinfo Windows APIs | Some process details can be restricted |
| Memory and threads | Windows performance information | OS reported |
| GPU engine activity | Windows PDH GPU Engine counters | Driver and counter dependent |
| NVIDIA power, temperature, clock and memory | NVML | NVIDIA driver and supported device |
| GPU inventory | DXGI and Win32_VideoController | Adapter and CIM availability |
| Storage health and temperature | Windows Storage Management | Device and permission dependent |
| Sleep and wake | Power-Troubleshooter system events | Windows sleep model dependent |
| Network activity | Windows interface counters | Virtual interfaces can duplicate traffic |
| Display brightness | WmiMonitorBrightness | Supported displays and drivers |

CPU package temperature and power are unavailable in this build. Other motherboard sensors and external wall meters are unavailable. Modern Standby detail may be incomplete. Unsupported readings remain unavailable.

PowerWatch does not install kernel drivers or change hardware settings.
