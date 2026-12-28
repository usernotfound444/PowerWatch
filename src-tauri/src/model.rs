use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub name: String,
    pub manufacturer: Option<String>,
    pub chemistry: Option<String>,
    pub charging: bool,
    pub discharging: bool,
    pub design_mwh: Option<f64>,
    pub full_mwh: Option<f64>,
    pub remaining_mwh: Option<f64>,
    pub health_pct: Option<f64>,
    pub rate_w: Option<f64>,
    pub voltage_mv: Option<u32>,
    pub cycles: Option<u32>,
    pub temperature_c: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub start_time: u64,
    pub cpu: f32,
    pub memory: u64,
    pub read_bytes: u64,
    pub written_bytes: u64,
    pub gpu: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gpu {
    pub name: String,
    pub vendor: String,
    pub driver: Option<String>,
    pub utilization: Option<f64>,
    pub temperature_c: Option<f64>,
    pub power_w: Option<f64>,
    pub memory_used: Option<u64>,
    pub memory_total: Option<u64>,
    pub clock_mhz: Option<u32>,
    pub fan_pct: Option<u32>,
    pub adapter_luid: Option<String>,
    pub dedicated_memory_used: Option<u64>,
    pub shared_memory_used: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Drive {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub available: u64,
    pub kind: String,
    pub file_system: String,
    pub temperature_c: Option<f64>,
    pub health: Option<String>,
    pub interface: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub cpu: String,
    pub logical_cores: usize,
    pub physical_cores: Option<usize>,
    pub os: String,
    pub form_factor: String,
    pub gpus: Vec<Gpu>,
    pub power_plan: Option<String>,
    pub power_plans: Vec<String>,
    pub brightness_pct: Option<f64>,
    pub brightness_sample_at: Option<i64>,
    pub capabilities: Vec<Capability>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub name: String,
    pub available: bool,
    pub source: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub timestamp: i64,
    pub ac_connected: Option<bool>,
    pub battery_pct: Option<f64>,
    pub batteries: Vec<Battery>,
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub frequency_mhz: Option<u64>,
    pub memory_total: u64,
    pub memory_used: u64,
    pub memory_available: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub process_count: usize,
    pub processes: Vec<Process>,
    pub gpus: Vec<Gpu>,
    pub gpu_engine_pct: Option<f64>,
    pub gpu_sample_at: Option<i64>,
    pub committed_bytes: Option<u64>,
    pub commit_limit: Option<u64>,
    pub cached_bytes: Option<u64>,
    pub thread_count: Option<u32>,
    pub network_received_bps: Option<f64>,
    pub network_sent_bps: Option<f64>,
    pub session_discharge_wh: Option<f64>,
    pub session_coverage_secs: f64,
    pub drives: Vec<Drive>,
    pub inventory: Inventory,
    pub runtime: Option<RuntimeEstimate>,
    pub findings: Vec<Finding>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeEstimate {
    pub short_minutes: Option<f64>,
    pub smooth_minutes: f64,
    pub low_minutes: f64,
    pub high_minutes: f64,
    pub samples: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub title: String,
    pub observation: String,
    pub source: String,
    pub explanation: String,
    pub action: String,
    pub limitation: String,
    pub severity: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub interval_secs: u64,
    pub gpu_interval_secs: u64,
    pub gpu_monitoring: bool,
    pub nvml_enabled: bool,
    pub gpu_on_battery: bool,
    pub background: bool,
    pub minimize_to_tray: bool,
    pub overlay_enabled: bool,
    pub start_with_windows: bool,
    pub pause_on_battery: bool,
    pub notifications: bool,
    pub low_battery: f64,
    pub charge_reminder: f64,
    pub rapid_discharge_w: f64,
    pub temperature_alert_c: f64,
    pub retention_days: u32,
    pub max_db_mb: u32,
    pub theme: String,
    pub profile: String,
    pub widgets: Vec<String>,
    pub overlay_metrics: Vec<String>,
    pub overlay_x: Option<i32>,
    pub overlay_y: Option<i32>,
    pub export_processes: bool,
    pub export_machine: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            interval_secs: 5,
            gpu_interval_secs: 30,
            gpu_monitoring: true,
            nvml_enabled: false,
            gpu_on_battery: false,
            background: false,
            minimize_to_tray: false,
            overlay_enabled: true,
            start_with_windows: false,
            pause_on_battery: false,
            notifications: true,
            low_battery: 20.0,
            charge_reminder: 80.0,
            rapid_discharge_w: 35.0,
            temperature_alert_c: 85.0,
            retention_days: 30,
            max_db_mb: 128,
            theme: "dark".into(),
            profile: "Balanced".into(),
            widgets: vec![
                "battery".into(),
                "cpu".into(),
                "memory".into(),
                "gpu".into(),
                "power".into(),
                "storage".into(),
            ],
            overlay_metrics: vec!["cpu".into(), "gpu".into(), "memory".into()],
            overlay_x: None,
            overlay_y: None,
            export_processes: false,
            export_machine: false,
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if !(2..=300).contains(&self.interval_secs)
            || !(10..=600).contains(&self.gpu_interval_secs)
            || !(1..=365).contains(&self.retention_days)
            || !(16..=1024).contains(&self.max_db_mb)
            || ![self.low_battery, self.charge_reminder]
                .iter()
                .all(|v| v.is_finite() && (1.0..=100.0).contains(v))
            || !self.rapid_discharge_w.is_finite()
            || !(1.0..=500.0).contains(&self.rapid_discharge_w)
            || !self.temperature_alert_c.is_finite()
            || !(20.0..=120.0).contains(&self.temperature_alert_c)
            || !["dark", "light", "system"].contains(&self.theme.as_str())
        {
            return Err("Settings contain an invalid value".into());
        }
        let allowed = [
            "battery",
            "cpu",
            "memory",
            "gpu",
            "power",
            "storage",
            "temperature",
        ];
        if self
            .widgets
            .iter()
            .chain(self.overlay_metrics.iter())
            .any(|v| !allowed.contains(&v.as_str()))
        {
            return Err("Unknown widget".into());
        }
        Ok(())
    }
}
