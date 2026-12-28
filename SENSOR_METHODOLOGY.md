# Sensor methodology

Battery class devices are enumerated with SetupAPI. Read-only device handles obtain a battery tag, information and status. Absolute capacities are in mWh, rate in mW and voltage in mV. Relative-capacity devices do not expose absolute energy or power in this interface. Invalid sentinel values are treated as unavailable.

CPU utilization uses differences in Windows system times for systems with up to 64 logical processors. Larger systems use the sysinfo Windows implementation. Per-core and process statistics use sysinfo sampling. Process CPU percentages are normalized across logical processors. Process I/O counters may include activity beyond physical disk access.

GPU Engine counters are grouped by engine and process. The overview shows the busiest observed engine. NVML readings are opt-in and reported per NVIDIA device. GPU polling is disabled on battery by default. NVML can wake a discrete GPU when enabled.

Inventory uses Windows CIM and Storage Management. Storage health status is a driver-reported indicator. Temperature sources are identified by device. ACPI thermal zones are not presented as CPU package temperatures.

Sleep events use Windows Power-Troubleshooter event data. Battery change uses the nearest valid samples within ten minutes on either side. A monitoring gap alone does not establish that sleep occurred.
