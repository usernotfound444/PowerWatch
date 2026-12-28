use crate::model::*;
use rusqlite::{params, Connection, DatabaseName, OpenFlags, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const VERSION: i32 = 3;
const APP_ID: i32 = 0x50575443;
pub type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub timestamp: i64,
    pub cpu: Option<f64>,
    pub memory: Option<f64>,
    pub battery: Option<f64>,
    pub gpu: Option<f64>,
    pub temperature: Option<f64>,
    pub discharge_w: Option<f64>,
    pub charge_w: Option<f64>,
    pub full_mwh: Option<f64>,
    pub design_mwh: Option<f64>,
    pub health_pct: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub start: i64,
    pub end: Option<i64>,
    pub initial: Option<f64>,
    pub final_pct: Option<f64>,
    pub complete: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    pub timestamp: i64,
    pub kind: String,
    pub message: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub start: i64,
    pub end: i64,
    pub before: Option<f64>,
    pub after: Option<f64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SleepEvent {
    pub start: i64,
    pub end: i64,
    pub reason: String,
    #[serde(default)]
    pub before: Option<f64>,
    #[serde(default)]
    pub after: Option<f64>,
}
pub struct Store {
    pub conn: Connection,
    pub path: PathBuf,
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(err)?;
        }
        let conn = Connection::open(path).map_err(err)?;
        conn.execute_batch("PRAGMA auto_vacuum=INCREMENTAL; PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA busy_timeout=5000;").map_err(err)?;
        let mut store = Self {
            conn,
            path: path.to_path_buf(),
        };
        store.migrate()?;
        Ok(store)
    }
    fn migrate(&mut self) -> Result<()> {
        let version: i32 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(err)?;
        if version > VERSION {
            return Err("Database was created by a newer PowerWatch version".into());
        }
        if version < 1 {
            self.conn.execute_batch(&format!("BEGIN IMMEDIATE;
            PRAGMA application_id={APP_ID};
            CREATE TABLE samples (ts INTEGER PRIMARY KEY, cpu REAL, memory REAL, battery REAL, gpu REAL, temperature REAL, discharge_w REAL, charge_w REAL, full_mwh REAL, design_mwh REAL);
            CREATE TABLE hourly (ts INTEGER PRIMARY KEY, n INTEGER NOT NULL, cpu REAL, memory REAL, battery REAL, gpu REAL, temperature REAL, discharge_w REAL, charge_w REAL, full_mwh REAL, design_mwh REAL);
            CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE profiles (name TEXT PRIMARY KEY, value TEXT NOT NULL);
            CREATE TABLE inventory (id INTEGER PRIMARY KEY CHECK(id=1), ts INTEGER NOT NULL, value TEXT NOT NULL);
            PRAGMA user_version=1; COMMIT;")).map_err(err)?;
        }
        if version < 2 {
            self.conn.execute_batch("BEGIN IMMEDIATE;
            CREATE TABLE sessions (id INTEGER PRIMARY KEY, start INTEGER NOT NULL, end INTEGER, initial REAL, final_pct REAL, complete INTEGER NOT NULL DEFAULT 0);
            CREATE INDEX sessions_start ON sessions(start);
            CREATE TABLE alerts (id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, kind TEXT NOT NULL, message TEXT NOT NULL);
            CREATE INDEX alerts_ts ON alerts(ts);
            CREATE TABLE gaps (id INTEGER PRIMARY KEY, start INTEGER NOT NULL, end INTEGER NOT NULL, before_pct REAL, after_pct REAL);
            CREATE INDEX gaps_start ON gaps(start);
            PRAGMA user_version=2; COMMIT;").map_err(err)?;
        }
        if version < 3 {
            self.conn.execute_batch("BEGIN IMMEDIATE;
            CREATE TABLE sleep_events (start INTEGER PRIMARY KEY, end INTEGER NOT NULL, reason TEXT NOT NULL, before_pct REAL, after_pct REAL);
            PRAGMA user_version=3; COMMIT;").map_err(err)?;
        }
        Ok(())
    }
    pub fn setting(&self) -> Result<Settings> {
        let value: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings WHERE key='settings'", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(err)?;
        match value {
            Some(v) => serde_json::from_str(&v).map_err(err),
            None => Ok(Settings::default()),
        }
    }
    pub fn save_settings(&self, value: &Settings) -> Result<()> {
        value.validate()?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO settings(key,value) VALUES('settings',?1)",
                [serde_json::to_string(value).map_err(err)?],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn save_inventory(&self, value: &Inventory) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO inventory(id,ts,value) VALUES(1,?1,?2)",
                params![now(), serde_json::to_string(value).map_err(err)?],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn save_sleep_events(&mut self, events: &[SleepEvent], retention_days: u32) -> Result<()> {
        let cleared: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM settings WHERE key='history_cleared_at'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        let cutoff = (now() - i64::from(retention_days) * 86_400_000)
            .max(cleared.and_then(|v| v.parse::<i64>().ok()).unwrap_or(0));
        let tx = self.conn.transaction().map_err(err)?;
        for event in events
            .iter()
            .filter(|v| v.start >= cutoff && v.end > v.start && v.end <= now())
        {
            let before:Option<f64>=tx.query_row("SELECT battery FROM samples WHERE ts<=?1 AND ts>=?2 AND battery IS NOT NULL ORDER BY ts DESC LIMIT 1",
                params![event.start,event.start-600_000],|r| r.get(0)).optional().map_err(err)?;
            let after:Option<f64>=tx.query_row("SELECT battery FROM samples WHERE ts>=?1 AND ts<=?2 AND battery IS NOT NULL ORDER BY ts LIMIT 1",
                params![event.end,event.end+600_000],|r| r.get(0)).optional().map_err(err)?;
            tx.execute("INSERT INTO sleep_events(start,end,reason,before_pct,after_pct) VALUES(?1,?2,?3,?4,?5)
                ON CONFLICT(start) DO UPDATE SET before_pct=COALESCE(excluded.before_pct,sleep_events.before_pct),after_pct=COALESCE(excluded.after_pct,sleep_events.after_pct)",
                params![event.start,event.end,event.reason,before,after]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }
    pub fn sleep_events(&self) -> Result<Vec<SleepEvent>> {
        let mut q=self.conn.prepare("SELECT start,end,reason,before_pct,after_pct FROM sleep_events ORDER BY start DESC LIMIT 200").map_err(err)?;
        let rows = q
            .query_map([], |r| {
                Ok(SleepEvent {
                    start: r.get(0)?,
                    end: r.get(1)?,
                    reason: r.get(2)?,
                    before: r.get(3)?,
                    after: r.get(4)?,
                })
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
    }
    pub fn record(
        &mut self,
        s: &Snapshot,
        previous: Option<&Snapshot>,
        interval: u64,
    ) -> Result<()> {
        let b = &s.batteries;
        let total = |f: fn(&Battery) -> Option<f64>| -> Option<f64> {
            let values: Option<Vec<f64>> = b.iter().map(f).collect();
            values.filter(|v| !v.is_empty()).map(|v| v.iter().sum())
        };
        let rate = total(|v| v.rate_w);
        let gpu = s
            .gpu_engine_pct
            .or_else(|| s.gpus.iter().filter_map(|g| g.utilization).reduce(f64::max));
        let temp = s
            .gpus
            .iter()
            .filter_map(|g| g.temperature_c)
            .chain(b.iter().filter_map(|v| v.temperature_c))
            .chain(s.drives.iter().filter_map(|d| d.temperature_c))
            .reduce(f64::max);
        let tx = self.conn.transaction().map_err(err)?;
        tx.execute(
            "INSERT OR REPLACE INTO samples VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                s.timestamp,
                s.cpu as f64,
                if s.memory_total > 0 {
                    Some(s.memory_used as f64 / s.memory_total as f64 * 100.0)
                } else {
                    None
                },
                s.battery_pct,
                gpu,
                temp,
                rate.filter(|v| *v < 0.0).map(|v| -v),
                rate.filter(|v| *v > 0.0),
                total(|v| v.full_mwh),
                total(|v| v.design_mwh)
            ],
        )
        .map_err(err)?;
        let charging = b.iter().any(|v| v.charging);
        let was = previous
            .map(|p| p.batteries.iter().any(|v| v.charging))
            .unwrap_or(false);
        if charging && !was {
            tx.execute(
                "INSERT INTO sessions(start,initial,final_pct,complete) VALUES(?1,?2,?2,0)",
                params![s.timestamp, s.battery_pct],
            )
            .map_err(err)?;
        } else if charging {
            tx.execute(
                "UPDATE sessions SET final_pct=?1 WHERE end IS NULL",
                params![s.battery_pct],
            )
            .map_err(err)?;
        } else if was {
            tx.execute(
                "UPDATE sessions SET end=?1,final_pct=?2,complete=1 WHERE end IS NULL",
                params![s.timestamp, s.battery_pct],
            )
            .map_err(err)?;
        }
        if let Some(p) = previous {
            let delta = s.timestamp - p.timestamp;
            if delta > (interval as i64 * 3000).max(60_000) {
                tx.execute(
                    "INSERT INTO gaps(start,end,before_pct,after_pct) VALUES(?1,?2,?3,?4)",
                    params![p.timestamp, s.timestamp, p.battery_pct, s.battery_pct],
                )
                .map_err(err)?;
                tx.execute(
                    "UPDATE sessions SET end=?1,complete=0 WHERE end IS NULL",
                    params![p.timestamp],
                )
                .map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }
    pub fn close_sessions(&self) -> Result<()> {
        self.conn.execute("UPDATE sessions SET end=COALESCE(end,(SELECT MAX(ts) FROM samples)),complete=0 WHERE end IS NULL",[]).map_err(err)?;
        Ok(())
    }
    pub fn add_alert(&self, a: &Alert) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO alerts(ts,kind,message) VALUES(?1,?2,?3)",
                params![a.timestamp, a.kind, a.message],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn alerts(&self) -> Result<Vec<Alert>> {
        let mut q = self
            .conn
            .prepare("SELECT ts,kind,message FROM alerts ORDER BY ts DESC LIMIT 200")
            .map_err(err)?;
        let rows = q
            .query_map([], |r| {
                Ok(Alert {
                    timestamp: r.get(0)?,
                    kind: r.get(1)?,
                    message: r.get(2)?,
                })
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
    }
    pub fn sessions(&self) -> Result<Vec<Session>> {
        let mut q = self.conn.prepare("SELECT start,end,initial,final_pct,complete FROM sessions ORDER BY start DESC LIMIT 500").map_err(err)?;
        let rows = q
            .query_map([], |r| {
                Ok(Session {
                    start: r.get(0)?,
                    end: r.get(1)?,
                    initial: r.get(2)?,
                    final_pct: r.get(3)?,
                    complete: r.get(4)?,
                })
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
    }
    pub fn gaps(&self) -> Result<Vec<Gap>> {
        let mut q = self
            .conn
            .prepare(
                "SELECT start,end,before_pct,after_pct FROM gaps ORDER BY start DESC LIMIT 200",
            )
            .map_err(err)?;
        let rows = q
            .query_map([], |r| {
                Ok(Gap {
                    start: r.get(0)?,
                    end: r.get(1)?,
                    before: r.get(2)?,
                    after: r.get(3)?,
                })
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
    }
    pub fn history(&self, start: i64, end: i64) -> Result<Vec<Point>> {
        if start < 0 || end <= start || end - start > 366 * 86_400_000 {
            return Err("Invalid history range".into());
        }
        let bucket = ((end - start) / 240).max(1000);
        let mut q = self.conn.prepare("WITH allrows AS (
            SELECT ts,1 AS n,cpu,memory,battery,gpu,temperature,discharge_w,charge_w,full_mwh,design_mwh FROM samples WHERE ts>=?1 AND ts<=?2
            UNION ALL SELECT ts,n,cpu,memory,battery,gpu,temperature,discharge_w,charge_w,full_mwh,design_mwh FROM hourly WHERE ts>=?1 AND ts<=?2)
            SELECT MIN(ts),SUM(cpu*n)/NULLIF(SUM(CASE WHEN cpu IS NOT NULL THEN n END),0),
            SUM(memory*n)/NULLIF(SUM(CASE WHEN memory IS NOT NULL THEN n END),0),
            SUM(battery*n)/NULLIF(SUM(CASE WHEN battery IS NOT NULL THEN n END),0),
            SUM(gpu*n)/NULLIF(SUM(CASE WHEN gpu IS NOT NULL THEN n END),0),
            SUM(temperature*n)/NULLIF(SUM(CASE WHEN temperature IS NOT NULL THEN n END),0),
            SUM(discharge_w*n)/NULLIF(SUM(CASE WHEN discharge_w IS NOT NULL THEN n END),0),
            SUM(charge_w*n)/NULLIF(SUM(CASE WHEN charge_w IS NOT NULL THEN n END),0),
            SUM(full_mwh*n)/NULLIF(SUM(CASE WHEN full_mwh IS NOT NULL THEN n END),0),
            SUM(design_mwh*n)/NULLIF(SUM(CASE WHEN design_mwh IS NOT NULL THEN n END),0)
            FROM allrows GROUP BY ts/?3 ORDER BY MIN(ts)").map_err(err)?;
        let rows = q
            .query_map(params![start, end, bucket], |r| {
                let full: Option<f64> = r.get(8)?;
                let design: Option<f64> = r.get(9)?;
                Ok(Point {
                    timestamp: r.get(0)?,
                    cpu: r.get(1)?,
                    memory: r.get(2)?,
                    battery: r.get(3)?,
                    gpu: r.get(4)?,
                    temperature: r.get(5)?,
                    discharge_w: r.get(6)?,
                    charge_w: r.get(7)?,
                    full_mwh: full,
                    design_mwh: design,
                    health_pct: full
                        .zip(design)
                        .filter(|(_, d)| *d > 0.0)
                        .map(|(f, d)| f / d * 100.0),
                })
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
    }
    pub fn prune(&mut self, settings: &Settings) -> Result<()> {
        let cutoff = (now() - 86_400_000) / 3_600_000 * 3_600_000;
        let oldest = now() - i64::from(settings.retention_days) * 86_400_000;
        let tx = self.conn.transaction().map_err(err)?;
        tx.execute("INSERT OR REPLACE INTO hourly SELECT (ts/3600000)*3600000,COUNT(*),AVG(cpu),AVG(memory),AVG(battery),AVG(gpu),AVG(temperature),AVG(discharge_w),AVG(charge_w),AVG(full_mwh),AVG(design_mwh) FROM samples WHERE ts<?1 GROUP BY ts/3600000",[cutoff]).map_err(err)?;
        tx.execute("DELETE FROM samples WHERE ts<?1", [cutoff])
            .map_err(err)?;
        for (table, col) in [
            ("samples", "ts"),
            ("hourly", "ts"),
            ("sessions", "start"),
            ("alerts", "ts"),
            ("gaps", "start"),
            ("sleep_events", "start"),
        ] {
            tx.execute(&format!("DELETE FROM {table} WHERE {col}<?1"), [oldest])
                .map_err(err)?;
        }
        tx.commit().map_err(err)?;
        for _ in 0..20 {
            if self.size_bytes()? <= u64::from(settings.max_db_mb) * 1024 * 1024 {
                break;
            }
            let changed = self.conn.execute("DELETE FROM samples WHERE ts IN (SELECT ts FROM samples ORDER BY ts LIMIT 1000)",[]).map_err(err)?
                + self.conn.execute("DELETE FROM hourly WHERE ts IN (SELECT ts FROM hourly ORDER BY ts LIMIT 100)",[]).map_err(err)?;
            self.conn
                .execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA incremental_vacuum(512);")
                .map_err(err)?;
            if changed == 0 {
                break;
            }
        }
        Ok(())
    }
    pub fn size_bytes(&self) -> Result<u64> {
        let pages: u64 = self
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .map_err(err)?;
        let size: u64 = self
            .conn
            .query_row("PRAGMA page_size", [], |r| r.get(0))
            .map_err(err)?;
        Ok(pages * size)
    }
    pub fn clear(&self) -> Result<()> {
        self.conn.execute_batch("BEGIN IMMEDIATE; DELETE FROM samples; DELETE FROM hourly; DELETE FROM sessions; DELETE FROM alerts; DELETE FROM gaps; DELETE FROM sleep_events; COMMIT; PRAGMA wal_checkpoint(TRUNCATE); PRAGMA incremental_vacuum;").map_err(err)
            .and_then(|_| self.conn.execute("INSERT OR REPLACE INTO settings(key,value) VALUES('history_cleared_at',?1)",[now().to_string()]).map(|_| ()).map_err(err))
    }
    pub fn backup(&self, path: &Path) -> Result<()> {
        if path == self.path {
            return Err("Choose a different backup file".into());
        }
        self.conn
            .backup(DatabaseName::Main, path, None)
            .map_err(err)
    }
    pub fn restore(&mut self, path: &Path) -> Result<()> {
        if path == self.path {
            return Err("Choose a different database".into());
        }
        let source =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(err)?;
        let integrity: String = source
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .map_err(err)?;
        let app: i32 = source
            .query_row("PRAGMA application_id", [], |r| r.get(0))
            .map_err(err)?;
        let version: i32 = source
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(err)?;
        if integrity != "ok" || app != APP_ID || !(1..=VERSION).contains(&version) {
            return Err("This is not a compatible PowerWatch backup".into());
        }
        let backup = rusqlite::backup::Backup::new(&source, &mut self.conn).map_err(err)?;
        backup
            .run_to_completion(128, std::time::Duration::from_millis(10), None)
            .map_err(err)?;
        drop(backup);
        self.migrate()
    }
    pub fn save_profile(&self, name: &str, value: &Settings) -> Result<()> {
        if name.trim().is_empty() || name.len() > 40 || name.chars().any(char::is_control) {
            return Err("Invalid profile name".into());
        }
        value.validate()?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO profiles(name,value) VALUES(?1,?2)",
                params![name, serde_json::to_string(value).map_err(err)?],
            )
            .map_err(err)?;
        Ok(())
    }
    pub fn profiles(&self) -> Result<Vec<(String, Settings)>> {
        let mut q = self
            .conn
            .prepare("SELECT name,value FROM profiles ORDER BY name")
            .map_err(err)?;
        let rows = q
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(err)?;
        let mut result = Vec::new();
        for row in rows {
            let (name, value) = row.map_err(err)?;
            if let Ok(s) = serde_json::from_str(&value) {
                result.push((name, s));
            }
        }
        Ok(result)
    }
}
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_backup_retention() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Store::open(&dir.path().join("live.db")).unwrap();
        let mut s = Snapshot {
            timestamp: now(),
            cpu: 42.0,
            ..Default::default()
        };
        s.battery_pct = Some(50.0);
        db.record(&s, None, 5).unwrap();
        assert_eq!(
            db.history(s.timestamp - 1000, s.timestamp + 1000)
                .unwrap()
                .len(),
            1
        );
        let backup = dir.path().join("backup.db");
        db.backup(&backup).unwrap();
        db.clear().unwrap();
        assert!(db
            .history(s.timestamp - 1000, s.timestamp + 1000)
            .unwrap()
            .is_empty());
        db.restore(&backup).unwrap();
        assert_eq!(
            db.history(s.timestamp - 1000, s.timestamp + 1000)
                .unwrap()
                .len(),
            1
        );
        db.prune(&Settings::default()).unwrap();
    }
    #[test]
    fn charging_transitions() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Store::open(&dir.path().join("live.db")).unwrap();
        let a = Snapshot {
            timestamp: now(),
            batteries: vec![Battery {
                charging: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        let b = Snapshot {
            timestamp: a.timestamp + 5000,
            ..Default::default()
        };
        db.record(&a, None, 5).unwrap();
        db.record(&b, Some(&a), 5).unwrap();
        let sessions = db.sessions().unwrap();
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].complete);
    }
}
