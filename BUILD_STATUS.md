# Build status

PowerWatch 1.0.0 targets Windows 11 x64. The release executable and current-user NSIS installer were built and run on the Acer Nitro Lite 16 NL16-71G.

## Verification

Frontend type checking, production build, ESLint and seven frontend tests passed. Rust formatting, Clippy and ten synthetic Rust tests passed. The separately invoked hardware probe passed on the test laptop. Windows UI automation invoked all 14 navigation buttons and requested a native test notification. The installed application launched, created its local database and uninstalled successfully.

The packaged app exported HTML, JSON and CSV. The JSON export omitted the machine name and process details by default. A backup restored the earlier settings and passed SQLite integrity checking. With background monitoring enabled in an isolated test database, sampling continued after the main window closed and the single-instance handler reopened it.

The laptop reported an Intel Core i5-13420H, 12 logical processors, Intel UHD Graphics, NVIDIA RTX 4050 Laptop GPU and one NVMe physical disk. Windows reported two sleep events and a healthy storage status. The battery reported 100% on AC, 52,829 mWh design capacity, 42,169 mWh full capacity, 79.82% capacity ratio, 189 cycles and 12,718 mV. These values are firmware estimates from one device. Windows CIM independently reported 100% and 42,169 mWh full capacity.

The Windows GPU counters returned activity. Opt-in NVIDIA NVML returned 0% utilization, 62°C and 14.231 W during the hardware probe. The installed NVIDIA tool independently reported approximately 61°C and 14.09 W at a different instant. Readings can change between samples. Battery temperature and disk temperature were unavailable on this device.

## Runtime measurements

An isolated 60-second sample on the test laptop measured 0.177% of machine CPU for the PowerWatch process tree during active monitoring and 0.043% while paused, normalized across 12 logical processors. Active native working set was 46.5 MiB and summed process-tree working sets were 543.9 MiB. Paused values were 44.4 MiB and 449.9 MiB. Shared pages can be counted more than once. The first native window handle appeared after 0.58 seconds in the active run and 0.53 seconds in the paused run. These single-run measurements include WebView2 and are not power measurements.

The active database, WAL and shared-memory files grew by 49,440 bytes during the 60.28-second sample. The paused files did not grow. WAL space can be reused, so this is a short observation and not a long-term growth rate. A separate run retained 14 samples, an inventory record and two sleep events after closing the app. The paused database contained no samples.

## Limitations

Physical charging transitions and battery discharge were not exercised on the plugged-in test laptop. Synthetic tests cover transitions and estimation. Runtime estimates require valid discharge samples. CPU package temperature and power, motherboard sensors and wall power are unavailable. Storage and battery sensors depend on drivers. Standby details depend on Windows event availability.

NVIDIA polling is opt-in and may wake a dedicated GPU. GPU polling on battery is disabled by default. The monitoring power overhead and GPU wake impact have not been measured with an external meter.

The installer is unsigned and may trigger SmartScreen. No signing certificate was supplied. Physical compatibility with other computers remains unverified.

## Reproduce

See [TESTING.md](TESTING.md) for automated checks. The Windows QA scripts use isolated data directories under the ignored .tools directory. The real hardware probe is ignored by default because NVML can wake a GPU.
