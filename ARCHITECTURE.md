# Architecture

The Tauri 2 shell hosts a React and TypeScript interface. Rust owns Windows access, validation, persistence, notifications, exports and tray integration. The interface invokes a small set of typed commands. No general shell or filesystem command is exposed to the webview.

A background Rust worker samples Windows battery and CPU counters, memory and processes. GPU counters and NVML use their own interval. A separate, infrequent inventory task collects Windows CIM and Storage Management information with a fixed, embedded PowerShell script. Shared snapshots are protected by read/write locks. SQLite access is serialized through a mutex.

The database stores numeric samples, hourly aggregates, sessions, alerts, sleep events, gaps, settings, profiles and the latest inventory. A paused worker stops collecting and closes incomplete charging sessions. Closing the main window exits unless background monitoring is enabled.

The overlay is a separate, always-on-top Tauri window. It uses the same local snapshot and does not inject into applications.
