use crate::model::*;

pub fn health_pct(full: u32, design: u32) -> Option<f64> {
    if full == 0 || design == 0 || full == u32::MAX || design == u32::MAX {
        None
    } else {
        Some(f64::from(full) / f64::from(design) * 100.0)
    }
}

pub fn runtime(
    remaining_mwh: Option<f64>,
    rates: &[f64],
    discharging: bool,
) -> Option<RuntimeEstimate> {
    if !discharging {
        return None;
    }
    let energy = remaining_mwh.filter(|v| v.is_finite() && *v > 0.0)? / 1000.0;
    let valid: Vec<f64> = rates
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.1 && *v < 1000.0)
        .collect();
    if valid.len() < 3 {
        return None;
    }
    let avg = valid.iter().sum::<f64>() / valid.len() as f64;
    let mut sorted = valid.clone();
    sorted.sort_by(f64::total_cmp);
    let lo = sorted[sorted.len() / 10];
    let hi = sorted[(sorted.len() * 9 / 10).min(sorted.len() - 1)];
    Some(RuntimeEstimate {
        short_minutes: valid.last().map(|r| energy / r * 60.0),
        smooth_minutes: energy / avg * 60.0,
        low_minutes: energy / hi * 60.0,
        high_minutes: energy / lo * 60.0,
        samples: valid.len(),
    })
}

pub fn integrate_wh(previous_w: f64, current_w: f64, seconds: f64, max_gap: f64) -> Option<f64> {
    if !previous_w.is_finite()
        || !current_w.is_finite()
        || !seconds.is_finite()
        || previous_w < 0.0
        || current_w < 0.0
        || seconds <= 0.0
        || seconds > max_gap
    {
        None
    } else {
        Some((previous_w + current_w) * 0.5 * seconds / 3600.0)
    }
}

pub fn cpu_percent(delta: u64, elapsed: u64) -> Option<f64> {
    if elapsed == 0 || delta > elapsed {
        None
    } else {
        Some(delta as f64 / elapsed as f64 * 100.0)
    }
}

pub fn process_identity(pid: u32, start: u64) -> (u32, u64) {
    (pid, start)
}

pub struct Observation {
    pub timestamp: i64,
    pub cpu: f32,
    pub discharge_w: Option<f64>,
}
impl Observation {
    pub fn from_snapshot(s: &Snapshot) -> Self {
        let rates: Option<Vec<f64>> = s
            .batteries
            .iter()
            .map(|b| {
                if b.discharging {
                    b.rate_w.filter(|v| *v < 0.0).map(|v| -v)
                } else {
                    None
                }
            })
            .collect();
        Self {
            timestamp: s.timestamp,
            cpu: s.cpu,
            discharge_w: rates.filter(|r| !r.is_empty()).map(|r| r.iter().sum()),
        }
    }
}

pub fn findings(s: &Snapshot, recent: &[Observation], cfg: &Settings) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut add = |title: &str,
                   observation: String,
                   source: &str,
                   explanation: &str,
                   action: &str,
                   limitation: &str,
                   severity: &str| {
        out.push(Finding {
            title: title.into(),
            observation,
            source: source.into(),
            explanation: explanation.into(),
            action: action.into(),
            limitation: limitation.into(),
            severity: severity.into(),
        });
    };
    let high: Vec<_> = recent.iter().rev().take_while(|v| v.cpu > 85.0).collect();
    let high_duration = high.last().map(|v| s.timestamp - v.timestamp).unwrap_or(0);
    if high.len() >= 3 && high_duration >= 30_000 {
        add(
            "High CPU activity",
            format!(
                "CPU utilization has exceeded 85% for at least {:.0} seconds across {} samples.",
                high_duration as f64 / 1000.0,
                high.len()
            ),
            "Windows CPU counters",
            "Running applications may be using most processor time.",
            "Review the process list for unnecessary work.",
            "Sampling can miss changes between readings.",
            "info",
        );
    }
    if let Some(g) = s
        .gpus
        .iter()
        .find(|g| g.vendor == "NVIDIA" && g.utilization.is_some_and(|v| v > 30.0))
    {
        if s.cpu < 25.0 {
            add(
                "Dedicated GPU activity during light CPU load",
                format!(
                    "{} reports {:.0}% utilization while CPU is at {:.0}%.",
                    g.name,
                    g.utilization.unwrap_or(0.0),
                    s.cpu
                ),
                "NVIDIA NVML and Windows CPU counters",
                "A graphics application may be active.",
                "Review graphics workloads if battery runtime is a concern.",
                "GPU activity can be expected for displays and graphics workloads.",
                "info",
            );
        }
    }
    let high_drain: Vec<_> = recent
        .iter()
        .rev()
        .take_while(|v| v.discharge_w.is_some_and(|w| w >= cfg.rapid_discharge_w))
        .collect();
    if high_drain.len() >= 3
        && high_drain
            .last()
            .is_some_and(|v| s.timestamp - v.timestamp >= 30_000)
    {
        add(
            "High observed battery discharge",
            format!(
                "Discharge has been at least {:.1} W across {} samples.",
                cfg.rapid_discharge_w,
                high_drain.len()
            ),
            "Windows battery class driver",
            "The current workload may be consuming substantial battery power.",
            "Review CPU and GPU activity, display brightness and the Windows power plan.",
            "Concurrent activity shows correlation. Individual application power is unavailable.",
            "info",
        );
    }
    if s.ac_connected == Some(false)
        && s.batteries.iter().any(|b| b.discharging)
        && s.network_received_bps
            .zip(s.network_sent_bps)
            .is_some_and(|(a, b)| a + b > 10.0 * 1024.0 * 1024.0)
    {
        add("High network activity on battery",format!("Network interfaces report {:.1} MiB/s combined.",
            (s.network_received_bps.unwrap_or(0.0)+s.network_sent_bps.unwrap_or(0.0))/1048576.0),
            "Windows network interface counters","Network transfers may contribute to power use.",
            "Review active downloads or synchronization if they are unexpected.",
            "Virtual interfaces can duplicate traffic and the counters do not establish power attribution.","info");
    }
    if let Some(brightness) = s.inventory.brightness_pct.filter(|v| *v >= 80.0) {
        if !high_drain.is_empty() {
            add(
                "Bright display during battery use",
                format!("The last reported brightness was {brightness:.0}%."),
                "Windows WmiMonitorBrightness",
                "Display brightness can contribute to battery use.",
                "Review brightness if a lower setting is comfortable.",
                "Brightness is sampled with hardware inventory and may have changed since then.",
                "info",
            );
        }
    }
    for (name, temp, source) in s
        .gpus
        .iter()
        .filter_map(|g| g.temperature_c.map(|t| (g.name.as_str(), t, "NVIDIA NVML")))
        .chain(s.batteries.iter().filter_map(|b| {
            b.temperature_c
                .map(|t| (b.name.as_str(), t, "Windows battery class driver"))
        }))
        .chain(s.drives.iter().filter_map(|d| {
            d.temperature_c
                .map(|t| (d.name.as_str(), t, "Windows Storage Management"))
        }))
    {
        if temp >= cfg.temperature_alert_c {
            add(
                "Temperature above configured threshold",
                format!("{name} reports {temp:.1} °C."),
                source,
                "The sensor exceeds your informational threshold.",
                "Review workload and ventilation, and consult device guidance.",
                "The threshold is user configured and may differ from manufacturer limits.",
                "warning",
            );
        }
    }
    if s.memory_total > 0 && (s.memory_available as f64 / s.memory_total as f64) < 0.1 {
        add(
            "Limited available memory",
            format!(
                "{:.1}% of physical memory is available.",
                s.memory_available as f64 / s.memory_total as f64 * 100.0
            ),
            "Windows memory counters",
            "Several active applications may be competing for memory.",
            "Review memory use in the process list.",
            "Windows can reclaim cached memory as needed.",
            "warning",
        );
    }
    for b in &s.batteries {
        if let Some(h) = b.health_pct.filter(|v| *v < 75.0) {
            add("Reduced reported battery capacity", format!("Full-charge capacity is {h:.1}% of design capacity."),
                "Windows battery class driver", "The battery may have aged or its capacity estimate may have changed.",
                "Watch the trend over time and consult the manufacturer if runtime is poor.",
                "Firmware capacity estimates vary and a single reading cannot determine replacement needs.", "warning");
        }
        if b.discharging && b.rate_w.is_some_and(|w| w < -35.0) && s.cpu > 60.0 {
            add(
                "High activity on battery",
                format!(
                    "Battery discharge {:.1} W with CPU at {:.0}%.",
                    -b.rate_w.unwrap_or(0.0),
                    s.cpu
                ),
                "Battery class driver and Windows CPU counters",
                "Processor activity may contribute to the observed drain.",
                "Review resource-intensive applications and the Windows power mode.",
                "Concurrent measurements show correlation and cannot attribute watts to a process.",
                "info",
            );
        }
    }
    for d in &s.drives {
        if d.health.as_deref().is_some_and(|v| {
            v.eq_ignore_ascii_case("warning") || v.eq_ignore_ascii_case("unhealthy")
        }) {
            add("Storage health warning",format!("{} reports {}.",d.name,d.health.as_deref().unwrap_or("unknown")),
                "Windows Storage Management","The device has reported a health warning.",
                "Review the manufacturer's diagnostic guidance and ensure important files are backed up.",
                "A reported health status cannot establish the full physical condition of a drive.","warning");
        }
        if !d.mount.is_empty() && d.total > 0 && (d.available as f64 / d.total as f64) < 0.1 {
            add(
                "Low free storage",
                format!(
                    "{} has {:.1}% free space.",
                    d.mount,
                    d.available as f64 / d.total as f64 * 100.0
                ),
                "Windows volume information",
                "The volume is nearly full.",
                "Review files and applications you no longer need.",
                "Free space alone does not indicate device health.",
                "warning",
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capacities() {
        assert_eq!(health_pct(105, 100), Some(105.0));
        assert_eq!(health_pct(0, 100), None);
        assert_eq!(health_pct(100, u32::MAX), None);
    }
    #[test]
    fn estimation() {
        assert!(runtime(Some(40000.0), &[10.0, 10.0], true).is_none());
        assert!(runtime(Some(40000.0), &[10.0; 3], false).is_none());
        assert_eq!(
            runtime(Some(40000.0), &[10.0; 3], true)
                .unwrap()
                .smooth_minutes,
            240.0
        );
        assert!(runtime(None, &[10.0; 3], true).is_none());
    }
    #[test]
    fn units_and_resets() {
        assert_eq!(integrate_wh(10.0, 20.0, 3600.0, 3600.0), Some(15.0));
        assert_eq!(integrate_wh(10.0, 20.0, 7200.0, 3600.0), None);
        assert_eq!(cpu_percent(10, 100), Some(10.0));
        assert_eq!(cpu_percent(101, 100), None);
        assert_ne!(process_identity(2, 10), process_identity(2, 11));
    }
    #[test]
    fn physical_disks_have_no_volume_free_space() {
        let s = Snapshot {
            drives: vec![Drive {
                name: "Physical disk".into(),
                total: 100,
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(!findings(&s, &[], &Settings::default())
            .iter()
            .any(|f| f.title == "Low free storage"));
    }
}
