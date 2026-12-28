# Database

SQLite runs in WAL mode with foreign keys enabled. Versioned migrations create samples, hourly aggregates, inventory, settings, profiles, charging sessions, alerts, gaps and sleep events. Timestamp primary keys and indexes support history queries.

Raw samples are retained for roughly 24 hours. Older samples are aggregated into hourly buckets. Retention and the database size target are configurable. Pruning runs periodically and can discard older samples when the size target is exceeded. The reported size is the allocated main database size and excludes temporary WAL files.

Backups use SQLite's online backup API. Restore checks the database application ID, schema version and integrity before replacing the live database. The current startup preference is preserved during restore. History deletion requires confirmation.
