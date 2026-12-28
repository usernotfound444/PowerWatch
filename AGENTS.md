# PowerWatch development

Preserve the offline-first design and use documented Windows interfaces. Keep missing readings null. Never invent sensor values or collect serial numbers, command lines or private file contents.

Validate Tauri command arguments and keep the capability list narrow. Changes to startup, history deletion and restoration require explicit user action. Avoid hardware controls and destructive maintenance features.

Run frontend build, lint and tests plus Rust formatting, Clippy and tests. Build the Windows installer when release behavior changes. Keep BUILD_STATUS.md accurate about real hardware verification and limitations.

Do not commit local databases, logs, credentials, build caches or installer binaries.
