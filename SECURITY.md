# Security

PowerWatch uses a restrictive Tauri content security policy and a limited capability file. Commands validate settings, history ranges, report formats and confirmation flags. File exports and backups use native file pickers.

Hardware access is read-only. The inventory script is embedded and fixed. The webview cannot supply commands or shell arguments. NVIDIA libraries are loaded from absolute driver installation paths when present. No third-party kernel driver is installed.

Startup registration is an opt-in current-user registry entry. PowerWatch does not modify security settings, firmware, voltages, clocks or thermal protections. Keep Windows and device drivers updated through their supported channels.

The installer is unsigned unless the distributor signs it with a legitimate certificate. Verify checksums before installation.
