use crate::{
    db::{self, Alert, Store},
    dxgi, engine,
    gpu::{Counters, GpuRead, Nvml},
    model::*,
    windows,
};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex, RwLock,
    },
    time::{Duration, Instant},
};
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

pub struct Shared {
    pub snapshot: RwLock<Option<Snapshot>>,
    pub settings: RwLock<Settings>,
    pub db: Mutex<Store>,
    pub paused: AtomicBool,
    pub active: AtomicBool,
    pub wake: Condvar,
    pub signal: Mutex<()>,
    extra: RwLock<Option<windows::ExtraInventory>>,
    inventory_busy: AtomicBool,
}
impl Shared {
    pub fn new(db: Store) -> Result<Arc<Self>, String> {
        let settings = db.setting()?;
        settings.validate()?;
        db.close_sessions()?;
        Ok(Arc::new(Self {
            snapshot: RwLock::new(None),
            settings: RwLock::new(settings),
            db: Mutex::new(db),
            paused: AtomicBool::new(false),
            active: AtomicBool::new(false),
            wake: Condvar::new(),
            signal: Mutex::new(()),
            extra: RwLock::new(None),
            inventory_busy: AtomicBool::new(false),
        }))
    }
    pub fn notify(&self) {
        self.wake.notify_all();
    }
}

#[derive(Default)]
struct AlertEngine {
    last: HashMap<String, i64>,
    high_cpu: u32,
}
impl AlertEngine {
    fn evaluate(&mut self, s: &Snapshot, prev: Option<&Snapshot>, cfg: &Settings) -> Vec<Alert> {
        let mut out = Vec::new();
        let mut emit = |key: &str, msg: String, cooldown: i64| {
            if self
                .last
                .get(key)
                .is_none_or(|t| s.timestamp - *t >= cooldown)
            {
                self.last.insert(key.to_string(), s.timestamp);
                out.push(Alert {
                    timestamp: s.timestamp,
                    kind: key.into(),
                    message: msg,
                });
            }
        };
        if let Some(pct) = s.battery_pct {
            if pct <= cfg.low_battery && s.ac_connected == Some(false) {
                emit(
                    "Low battery",
                    format!("Battery is at {pct:.0}%."),
                    30 * 60_000,
                );
            }
            if let Some(old) = prev {
                if old.battery_pct.is_some_and(|p| p < cfg.charge_reminder)
                    && pct >= cfg.charge_reminder
                    && s.batteries.iter().any(|b| b.charging)
                {
                    emit(
                        "Charging reminder",
                        format!("Battery reached {pct:.0}%. This reminder does not stop charging."),
                        60 * 60_000,
                    );
                }
            }
        }
        if let Some(old) = prev {
            let was = old.batteries.iter().any(|b| b.charging);
            let is = s.batteries.iter().any(|b| b.charging);
            if was != is && !s.batteries.is_empty() {
                emit(
                    if is {
                        "Charging started"
                    } else {
                        "Charging stopped"
                    },
                    if is {
                        "Battery charging started.".into()
                    } else {
                        "Battery charging stopped.".into()
                    },
                    60_000,
                );
            }
        }
        if let Some(w) = s
            .batteries
            .iter()
            .filter_map(|b| b.rate_w)
            .filter(|w| *w < 0.0)
            .map(|w| -w)
            .reduce(|a, b| a + b)
        {
            if w >= cfg.rapid_discharge_w {
                emit(
                    "Rapid discharge",
                    format!("Battery discharge is {w:.1} W."),
                    30 * 60_000,
                );
            }
        }
        if s.cpu > 90.0 {
            self.high_cpu = self.high_cpu.saturating_add(1);
        } else {
            self.high_cpu = 0;
        }
        if self.high_cpu >= 3 {
            emit(
                "High CPU",
                format!(
                    "CPU utilization is {:.0}% across at least three samples.",
                    s.cpu
                ),
                30 * 60_000,
            );
        }
        for (name, temp) in s
            .gpus
            .iter()
            .filter_map(|g| g.temperature_c.map(|t| (g.name.as_str(), t)))
            .chain(
                s.drives
                    .iter()
                    .filter_map(|d| d.temperature_c.map(|t| (d.name.as_str(), t))),
            )
            .chain(
                s.batteries
                    .iter()
                    .filter_map(|b| b.temperature_c.map(|t| (b.name.as_str(), t))),
            )
        {
            if temp >= cfg.temperature_alert_c {
                emit(
                    &format!("Temperature: {name}"),
                    format!("{name} reports {temp:.1} °C, above your informational threshold."),
                    30 * 60_000,
                );
            }
        }
        for d in &s.drives {
            if d.health.as_deref().is_some_and(|v| {
                v.eq_ignore_ascii_case("warning") || v.eq_ignore_ascii_case("unhealthy")
            }) {
                emit(
                    &format!("Storage: {}", d.name),
                    format!(
                        "Windows reports {} health as {}.",
                        d.name,
                        d.health.as_deref().unwrap_or("unknown")
                    ),
                    60 * 60_000,
                );
            }
        }
        out
    }
}

pub fn start(app: AppHandle, shared: Arc<Shared>) {
    std::thread::spawn(move || {
        let mut sys = System::new();
        sys.refresh_cpu_all();
        sys.refresh_memory();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        let mut disks = Disks::new_with_refreshed_list();
        let mut networks = Networks::new_with_refreshed_list();
        let mut last_network = Instant::now();
        let mut network_ready = false;
        let mut last_brightness: Option<f64> = None;
        let mut last_disk = Instant::now();
        let mut last_inventory = Instant::now() - Duration::from_secs(901);
        let mut last_gpu = Instant::now() - Duration::from_secs(601);
        let mut last_prune = Instant::now() - Duration::from_secs(901);
        let mut plans = (None, Vec::new());
        let mut nvml: Option<Nvml> = None;
        let mut counters: Option<Counters> = None;
        let mut gpu_values = Vec::<Gpu>::new();
        let mut gpu_read = GpuRead::default();
        let mut adapters = dxgi::adapters();
        let mut gpu_peak = None;
        let mut gpu_at = None;
        let mut process_gpu = HashMap::<(u32, u64), f64>::new();
        let mut previous: Option<Snapshot> = None;
        let mut saved_inventory_at = None;
        let mut rates = VecDeque::<(i64, f64, f32, Option<f64>, Option<String>)>::new();
        let mut observations = VecDeque::<engine::Observation>::new();
        let mut last_cpu = windows::cpu_times();
        let mut discharge_wh: Option<f64> = None;
        let mut coverage_secs = 0.0;
        let mut alerts = AlertEngine::default();
        loop {
            let cfg = shared.settings.read().unwrap().clone();
            let main_visible = app.get_webview_window("main").is_some_and(|w| {
                w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false)
            });
            let overlay_visible = app
                .get_webview_window("overlay")
                .is_some_and(|w| w.is_visible().unwrap_or(false));
            let (ac, pct, batteries) = if !shared.paused.load(Ordering::Relaxed)
                && (cfg.background || main_visible || overlay_visible)
            {
                windows::battery_status()
            } else {
                (None, None, Vec::new())
            };
            let should_run = !shared.paused.load(Ordering::Relaxed)
                && (cfg.background || main_visible || overlay_visible)
                && !(cfg.pause_on_battery && ac == Some(false));
            if !should_run {
                if previous.take().is_some() {
                    let _ = shared.db.lock().unwrap().close_sessions();
                }
                last_cpu = None;
                shared.active.store(false, Ordering::Relaxed);
                nvml = None;
                counters = None;
                gpu_values.clear();
                gpu_read = GpuRead::default();
                gpu_peak = None;
                gpu_at = None;
                process_gpu.clear();
                rates.clear();
                observations.clear();
                network_ready = false;
            } else {
                shared.active.store(true, Ordering::Relaxed);
                sys.refresh_cpu_all();
                sys.refresh_memory();
                sys.refresh_processes(ProcessesToUpdate::All, true);
                networks.refresh(true);
                let network_seconds = last_network.elapsed().as_secs_f64();
                last_network = Instant::now();
                let received = if network_ready && network_seconds > 0.1 {
                    Some(
                        networks
                            .list()
                            .values()
                            .map(|n| n.received() as f64)
                            .sum::<f64>()
                            / network_seconds,
                    )
                } else {
                    None
                };
                let sent = if network_ready && network_seconds > 0.1 {
                    Some(
                        networks
                            .list()
                            .values()
                            .map(|n| n.transmitted() as f64)
                            .sum::<f64>()
                            / network_seconds,
                    )
                } else {
                    None
                };
                network_ready = true;
                if last_disk.elapsed() >= Duration::from_secs(60) {
                    disks.refresh(true);
                    plans = windows::power_plans();
                    last_disk = Instant::now();
                }
                if last_inventory.elapsed() >= Duration::from_secs(900)
                    && !shared.inventory_busy.swap(true, Ordering::AcqRel)
                {
                    adapters = dxgi::adapters();
                    last_inventory = Instant::now();
                    let state = Arc::clone(&shared);
                    std::thread::spawn(move || {
                        if let Some(extra) = windows::inventory() {
                            let days = state.settings.read().unwrap().retention_days;
                            let _ = state
                                .db
                                .lock()
                                .unwrap()
                                .save_sleep_events(&extra.sleep_events, days);
                            *state.extra.write().unwrap() = Some(extra);
                        }
                        state.inventory_busy.store(false, Ordering::Release);
                    });
                    plans = windows::power_plans();
                }
                let allow_gpu = cfg.gpu_monitoring
                    && (cfg.gpu_on_battery
                        || ac == Some(true)
                        || (ac.is_none() && batteries.is_empty() && pct.is_none()));
                if !allow_gpu {
                    nvml = None;
                    counters = None;
                    gpu_values.clear();
                    gpu_read = GpuRead::default();
                    gpu_peak = None;
                    gpu_at = None;
                    process_gpu.clear();
                } else if last_gpu.elapsed() >= Duration::from_secs(cfg.gpu_interval_secs)
                    || gpu_at.is_none()
                {
                    if counters.is_none() {
                        counters = Counters::open();
                    }
                    if !cfg.nvml_enabled {
                        nvml = None;
                        gpu_values.clear();
                    } else if nvml.is_none() {
                        nvml = Nvml::open();
                    }
                    gpu_values = nvml.as_ref().map(Nvml::read).unwrap_or_default();
                    gpu_read = counters.as_ref().map(Counters::read).unwrap_or_default();
                    gpu_peak = gpu_read.peak;
                    process_gpu = gpu_read
                        .processes
                        .clone()
                        .into_iter()
                        .filter_map(|(pid, v)| {
                            sys.process(sysinfo::Pid::from_u32(pid))
                                .map(|p| (engine::process_identity(pid, p.start_time()), v))
                        })
                        .collect();
                    gpu_at = Some(db::now());
                    last_gpu = Instant::now();
                }
                let extra = shared.extra.read().unwrap();
                let first_cpu = sys.cpus().first();
                if adapters.is_empty() {
                    adapters = dxgi::adapters();
                }
                let mut gpus = adapters.clone();
                if let Some(extra) = extra.as_ref() {
                    for detected in &extra.gpus {
                        if let Some(g) = gpus
                            .iter_mut()
                            .find(|g| g.name.eq_ignore_ascii_case(&detected.name))
                        {
                            g.driver = detected.driver.clone();
                        } else if !gpus
                            .iter()
                            .any(|g| g.name.eq_ignore_ascii_case(&detected.name))
                        {
                            gpus.push(detected.clone());
                        }
                    }
                }
                for g in &mut gpus {
                    if let Some(luid) = g.adapter_luid.as_ref() {
                        g.utilization = gpu_read.adapters.get(luid).copied();
                        g.dedicated_memory_used = gpu_read.dedicated.get(luid).copied();
                        g.shared_memory_used = gpu_read.shared.get(luid).copied();
                        g.memory_used = g.dedicated_memory_used;
                    }
                }
                for measured in &gpu_values {
                    if let Some(g) = gpus.iter_mut().find(|g| {
                        g.vendor == "NVIDIA"
                            && (g.name.eq_ignore_ascii_case(&measured.name)
                                || measured.name.contains(&g.name)
                                || g.name.contains(&measured.name))
                    }) {
                        let driver = g.driver.clone();
                        let luid = g.adapter_luid.clone();
                        let dedicated = g.dedicated_memory_used;
                        let shared = g.shared_memory_used;
                        *g = measured.clone();
                        g.driver = driver;
                        g.adapter_luid = luid;
                        g.dedicated_memory_used = dedicated;
                        g.shared_memory_used = shared;
                    } else {
                        gpus.push(measured.clone());
                    }
                }
                let mut drives: Vec<Drive> = disks
                    .list()
                    .iter()
                    .filter(|d| d.total_space() > 0)
                    .map(|d| Drive {
                        name: d.name().to_string_lossy().into_owned(),
                        mount: d.mount_point().to_string_lossy().into_owned(),
                        total: d.total_space(),
                        available: d.available_space(),
                        kind: format!("{:?}", d.kind()),
                        file_system: d.file_system().to_string_lossy().into_owned(),
                        ..Default::default()
                    })
                    .collect();
                if let Some(e) = extra.as_ref() {
                    drives.extend(e.drives.clone());
                }
                let mut caps = vec![
                    Capability {
                        name: "Battery capacity".into(),
                        available: batteries
                            .iter()
                            .any(|b| b.full_mwh.is_some() && b.design_mwh.is_some()),
                        source: "Windows battery class driver".into(),
                    },
                    Capability {
                        name: "Battery rate".into(),
                        available: batteries.iter().any(|b| b.rate_w.is_some()),
                        source: "Windows battery class driver".into(),
                    },
                    Capability {
                        name: "GPU engine utilization".into(),
                        available: gpu_peak.is_some(),
                        source: "Windows performance counters".into(),
                    },
                    Capability {
                        name: "NVIDIA sensors".into(),
                        available: !gpu_values.is_empty(),
                        source: "NVIDIA NVML, when enabled".into(),
                    },
                    Capability {
                        name: "Storage health".into(),
                        available: drives
                            .iter()
                            .any(|d| d.health.as_ref().is_some_and(|v| !v.is_empty())),
                        source: "Windows Storage Management".into(),
                    },
                    Capability {
                        name: "CPU temperature".into(),
                        available: false,
                        source: "No supported CPU package sensor interface configured".into(),
                    },
                    Capability {
                        name: "CPU package power".into(),
                        available: false,
                        source: "No supported package power interface configured".into(),
                    },
                ];
                caps.push(Capability {
                    name: "Battery temperature".into(),
                    available: batteries.iter().any(|b| b.temperature_c.is_some()),
                    source: "Windows battery class driver".into(),
                });
                let inventory = Inventory {
                    cpu: first_cpu
                        .map(|c| c.brand().to_string())
                        .unwrap_or_else(|| "Unavailable".into()),
                    logical_cores: sys.cpus().len(),
                    physical_cores: sys.physical_core_count(),
                    os: extra
                        .as_ref()
                        .map(|e| e.os.clone())
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| System::long_os_version().unwrap_or_default()),
                    form_factor: extra
                        .as_ref()
                        .map(|e| e.form_factor.clone())
                        .unwrap_or_else(|| "Unknown".into()),
                    gpus: extra.as_ref().map(|e| e.gpus.clone()).unwrap_or_default(),
                    power_plan: plans.0.clone(),
                    power_plans: plans.1.clone(),
                    brightness_pct: extra.as_ref().and_then(|e| e.brightness_pct),
                    brightness_sample_at: extra.as_ref().and_then(|e| e.sampled_at),
                    capabilities: caps,
                };
                drop(extra);
                let cores = sys.cpus().iter().map(|c| c.cpu_usage()).collect::<Vec<_>>();
                let core_count = cores.len().max(1) as f32;
                let processes = sys
                    .processes()
                    .iter()
                    .map(|(pid, p)| {
                        let io = p.disk_usage();
                        let id = pid.as_u32();
                        Process {
                            pid: id,
                            name: p.name().to_string_lossy().into_owned(),
                            start_time: p.start_time(),
                            cpu: (p.cpu_usage() / core_count).clamp(0.0, 100.0),
                            memory: p.memory(),
                            read_bytes: io.read_bytes,
                            written_bytes: io.written_bytes,
                            gpu: process_gpu
                                .get(&engine::process_identity(id, p.start_time()))
                                .copied(),
                        }
                    })
                    .collect::<Vec<_>>();
                let (commit, limit, cache, threads) = windows::performance();
                let times = windows::cpu_times();
                let cpu = if cores.len() <= 64 {
                    last_cpu
                        .zip(times)
                        .and_then(|((i, k, u), (ni, nk, nu))| {
                            let idle = ni.checked_sub(i)?;
                            let total = nk.checked_sub(k)?.checked_add(nu.checked_sub(u)?)?;
                            engine::cpu_percent(total.checked_sub(idle)?, total)
                        })
                        .map(|v| v as f32)
                        .unwrap_or_else(|| sys.global_cpu_usage())
                } else {
                    sys.global_cpu_usage()
                };
                last_cpu = times;
                let mut snap = Snapshot {
                    timestamp: db::now(),
                    ac_connected: ac,
                    battery_pct: pct,
                    batteries,
                    cpu,
                    cores,
                    frequency_mhz: first_cpu.map(|c| c.frequency()).filter(|f| *f > 0),
                    memory_total: sys.total_memory(),
                    memory_used: sys.used_memory(),
                    memory_available: sys.available_memory(),
                    swap_total: sys.total_swap(),
                    swap_used: sys.used_swap(),
                    process_count: processes.len(),
                    processes,
                    gpus,
                    gpu_engine_pct: gpu_peak,
                    gpu_sample_at: gpu_at,
                    drives,
                    inventory,
                    committed_bytes: commit,
                    commit_limit: limit,
                    cached_bytes: cache,
                    thread_count: threads,
                    network_received_bps: received,
                    network_sent_bps: sent,
                    session_discharge_wh: discharge_wh,
                    session_coverage_secs: coverage_secs,
                    runtime: None,
                    findings: Vec::new(),
                };
                let discharging = ac == Some(false) && snap.batteries.iter().any(|b| b.discharging);
                if discharging {
                    if let (Some(a), Some(b)) = (last_brightness, snap.inventory.brightness_pct) {
                        if (a - b).abs() > 10.0 {
                            rates.clear();
                        }
                    }
                    last_brightness = snap.inventory.brightness_pct;
                    let rate: Option<Vec<f64>> = snap
                        .batteries
                        .iter()
                        .map(|b| b.rate_w.filter(|r| *r <= 0.0).map(|r| -r))
                        .collect();
                    if let Some(r) = rate
                        .filter(|v| !v.is_empty())
                        .map(|v| v.iter().sum::<f64>())
                        .filter(|v| *v > 0.1)
                    {
                        if rates
                            .back()
                            .is_some_and(|(_, _, _, _, plan)| *plan != snap.inventory.power_plan)
                        {
                            rates.clear();
                        }
                        rates.push_back((
                            snap.timestamp,
                            r,
                            snap.cpu,
                            snap.gpu_engine_pct,
                            snap.inventory.power_plan.clone(),
                        ));
                    }
                    while rates
                        .front()
                        .is_some_and(|(t, ..)| snap.timestamp - *t > 300_000)
                    {
                        rates.pop_front();
                    }
                    let remaining: Option<Vec<f64>> =
                        snap.batteries.iter().map(|b| b.remaining_mwh).collect();
                    let energy = remaining.filter(|v| !v.is_empty()).map(|v| v.iter().sum());
                    let similar: Vec<f64> = rates
                        .iter()
                        .filter(|(_, _, cpu, gpu, _)| {
                            (*cpu - snap.cpu).abs() <= 20.0
                                && match (*gpu, snap.gpu_engine_pct) {
                                    (Some(a), Some(b)) => (a - b).abs() <= 25.0,
                                    _ => true,
                                }
                        })
                        .map(|(_, r, ..)| *r)
                        .collect();
                    let all: Vec<f64> = rates.iter().map(|(_, r, ..)| *r).collect();
                    snap.runtime = engine::runtime(
                        energy,
                        if similar.len() >= 3 { &similar } else { &all },
                        true,
                    );
                } else {
                    rates.clear();
                }
                let discharge = |v: &Snapshot| -> Option<f64> {
                    if v.ac_connected != Some(false) || v.batteries.is_empty() {
                        return None;
                    }
                    let rates: Option<Vec<f64>> = v
                        .batteries
                        .iter()
                        .map(|b| b.rate_w.filter(|w| *w <= 0.0).map(|w| -w))
                        .collect();
                    rates.map(|v| v.iter().sum())
                };
                if let Some((p, a, b)) = previous
                    .as_ref()
                    .and_then(|p| Some((p, discharge(p)?, discharge(&snap)?)))
                {
                    let secs = (snap.timestamp - p.timestamp) as f64 / 1000.0;
                    if let Some(wh) =
                        engine::integrate_wh(a, b, secs, (cfg.interval_secs as f64 * 3.0).max(60.0))
                    {
                        discharge_wh = Some(discharge_wh.unwrap_or(0.0) + wh);
                        coverage_secs += secs;
                    }
                }
                snap.session_discharge_wh = discharge_wh;
                snap.session_coverage_secs = coverage_secs;
                if observations.back().is_some_and(|v| {
                    snap.timestamp - v.timestamp > (cfg.interval_secs as i64 * 3000).max(60_000)
                }) {
                    observations.clear();
                }
                observations.push_back(engine::Observation::from_snapshot(&snap));
                while observations
                    .front()
                    .is_some_and(|v| snap.timestamp - v.timestamp > 900_000)
                {
                    observations.pop_front();
                }
                snap.findings = engine::findings(&snap, observations.make_contiguous(), &cfg);
                let events = alerts.evaluate(&snap, previous.as_ref(), &cfg);
                {
                    let mut db = shared.db.lock().unwrap();
                    if let Err(e) = db.record(&snap, previous.as_ref(), cfg.interval_secs) {
                        eprintln!("History write failed: {e}");
                    }
                    for event in events {
                        let _ = db.add_alert(&event);
                        if cfg.notifications {
                            let _ = app
                                .notification()
                                .builder()
                                .title(format!("PowerWatch · {}", event.kind))
                                .body(event.message)
                                .show();
                        }
                    }
                    if (previous.is_none()
                        || snap.inventory.brightness_sample_at != saved_inventory_at)
                        && db.save_inventory(&snap.inventory).is_ok()
                    {
                        saved_inventory_at = snap.inventory.brightness_sample_at;
                    }
                    if last_prune.elapsed() >= Duration::from_secs(900) {
                        let _ = db.prune(&cfg);
                        last_prune = Instant::now();
                    }
                }
                previous = Some(snap.clone());
                *shared.snapshot.write().unwrap() = Some(snap);
            }
            let guard = shared.signal.lock().unwrap();
            let _ = shared
                .wake
                .wait_timeout(guard, Duration::from_secs(cfg.interval_secs));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cooldown_and_transitions() {
        let cfg = Settings::default();
        let mut e = AlertEngine::default();
        let mut s = Snapshot {
            timestamp: 1000,
            battery_pct: Some(10.0),
            ac_connected: Some(false),
            ..Default::default()
        };
        assert_eq!(e.evaluate(&s, None, &cfg).len(), 1);
        s.timestamp = 2000;
        assert!(e.evaluate(&s, None, &cfg).is_empty());
        s.gpus.push(Gpu {
            temperature_c: Some(90.0),
            name: "Test".into(),
            ..Default::default()
        });
        assert_eq!(e.evaluate(&s, None, &cfg).len(), 1);
    }
}
