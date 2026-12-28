use crate::model::Gpu;
use libloading::Library;
use std::{
    collections::HashMap,
    ffi::{c_char, c_void},
    mem::size_of,
    path::PathBuf,
    ptr::null_mut,
};
use windows_sys::Win32::System::Performance::*;

type Init = unsafe extern "C" fn() -> u32;
type Count = unsafe extern "C" fn(*mut u32) -> u32;
type Handle = unsafe extern "C" fn(u32, *mut *mut c_void) -> u32;
type Name = unsafe extern "C" fn(*mut c_void, *mut c_char, u32) -> u32;
type Value = unsafe extern "C" fn(*mut c_void, *mut u32) -> u32;
type Util = unsafe extern "C" fn(*mut c_void, *mut Utilization) -> u32;
type Mem = unsafe extern "C" fn(*mut c_void, *mut Memory) -> u32;
type Temp = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> u32;
type Clock = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> u32;
#[repr(C)]
#[derive(Default)]
struct Utilization {
    gpu: u32,
    memory: u32,
}
#[repr(C)]
#[derive(Default)]
struct Memory {
    total: u64,
    free: u64,
    used: u64,
}

pub struct Nvml {
    _library: Library,
    shutdown: Init,
    count: Count,
    handle: Handle,
    name: Name,
    util: Option<Util>,
    memory: Option<Mem>,
    temperature: Option<Temp>,
    power: Option<Value>,
    clock: Option<Clock>,
    fan: Option<Value>,
}
impl Nvml {
    pub fn open() -> Option<Self> {
        let root = std::env::var_os("SystemRoot").map(PathBuf::from)?;
        let mut paths = vec![root.join("System32").join("nvml.dll")];
        if let Some(p) = std::env::var_os("ProgramW6432") {
            paths.push(
                PathBuf::from(p)
                    .join("NVIDIA Corporation")
                    .join("NVSMI")
                    .join("nvml.dll"),
            );
        }
        for path in paths {
            if !path.is_file() {
                continue;
            }
            unsafe {
                let Ok(lib) = Library::new(path) else {
                    continue;
                };
                let get = |n: &[u8]| lib.get::<Init>(n).ok().map(|s| *s);
                let Some(init) = get(b"nvmlInit_v2\0") else {
                    continue;
                };
                let Some(shutdown) = get(b"nvmlShutdown\0") else {
                    continue;
                };
                let count = lib
                    .get::<Count>(b"nvmlDeviceGetCount_v2\0")
                    .ok()
                    .map(|s| *s);
                let handle = lib
                    .get::<Handle>(b"nvmlDeviceGetHandleByIndex_v2\0")
                    .ok()
                    .map(|s| *s);
                let name = lib.get::<Name>(b"nvmlDeviceGetName\0").ok().map(|s| *s);
                let (Some(count), Some(handle), Some(name)) = (count, handle, name) else {
                    continue;
                };
                let util = lib
                    .get::<Util>(b"nvmlDeviceGetUtilizationRates\0")
                    .ok()
                    .map(|s| *s);
                let memory = lib
                    .get::<Mem>(b"nvmlDeviceGetMemoryInfo\0")
                    .ok()
                    .map(|s| *s);
                let temperature = lib
                    .get::<Temp>(b"nvmlDeviceGetTemperature\0")
                    .ok()
                    .map(|s| *s);
                let power = lib
                    .get::<Value>(b"nvmlDeviceGetPowerUsage\0")
                    .ok()
                    .map(|s| *s);
                let clock = lib
                    .get::<Clock>(b"nvmlDeviceGetClockInfo\0")
                    .ok()
                    .map(|s| *s);
                let fan = lib
                    .get::<Value>(b"nvmlDeviceGetFanSpeed\0")
                    .ok()
                    .map(|s| *s);
                if init() != 0 {
                    continue;
                }
                return Some(Self {
                    _library: lib,
                    shutdown,
                    count,
                    handle,
                    name,
                    util,
                    memory,
                    temperature,
                    power,
                    clock,
                    fan,
                });
            }
        }
        None
    }
    pub fn read(&self) -> Vec<Gpu> {
        unsafe {
            let mut count = 0;
            if (self.count)(&mut count) != 0 {
                return Vec::new();
            }
            let mut out = Vec::new();
            for index in 0..count.min(32) {
                let mut handle = null_mut();
                if (self.handle)(index, &mut handle) != 0 || handle.is_null() {
                    continue;
                }
                let mut name = [0i8; 128];
                if (self.name)(handle, name.as_mut_ptr(), name.len() as u32) != 0 {
                    continue;
                }
                let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
                let name = String::from_utf8_lossy(
                    &name[..end].iter().map(|c| *c as u8).collect::<Vec<_>>(),
                )
                .into_owned();
                let val = |f: Option<Value>| -> Option<u32> {
                    let mut v = 0;
                    f.filter(|fun| fun(handle, &mut v) == 0).map(|_| v)
                };
                let mut util = Utilization::default();
                let utilization = self
                    .util
                    .filter(|f| f(handle, &mut util) == 0)
                    .map(|_| util.gpu as f64);
                let mut mem = Memory::default();
                let memory_ok = self.memory.is_some_and(|f| f(handle, &mut mem) == 0);
                let mut t = 0;
                let temperature_c = self
                    .temperature
                    .filter(|f| f(handle, 0, &mut t) == 0)
                    .map(|_| t as f64);
                let mut clock = 0;
                let clock_mhz = self
                    .clock
                    .filter(|f| f(handle, 0, &mut clock) == 0)
                    .map(|_| clock);
                out.push(Gpu {
                    name,
                    vendor: "NVIDIA".into(),
                    driver: None,
                    utilization,
                    temperature_c,
                    power_w: val(self.power).map(|v| v as f64 / 1000.0),
                    memory_used: memory_ok.then_some(mem.used),
                    memory_total: memory_ok.then_some(mem.total),
                    clock_mhz,
                    fan_pct: val(self.fan),
                    ..Default::default()
                });
            }
            out
        }
    }
}
impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
        }
    }
}

#[derive(Default)]
pub struct GpuRead {
    pub peak: Option<f64>,
    pub processes: HashMap<u32, f64>,
    pub adapters: HashMap<String, f64>,
    pub dedicated: HashMap<String, u64>,
    pub shared: HashMap<String, u64>,
}
pub struct Counters {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    dedicated: Option<PDH_HCOUNTER>,
    shared: Option<PDH_HCOUNTER>,
}
fn counter_values(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
    unsafe {
        let mut bytes = 0;
        let mut count = 0;
        PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut bytes,
            &mut count,
            std::ptr::null_mut(),
        );
        if bytes == 0 || bytes > 32 * 1024 * 1024 {
            return Vec::new();
        }
        let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
        let ptr = buffer.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, ptr) != 0
            || count as usize > buffer.len() * 8 / size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>()
        {
            return Vec::new();
        }
        let mut out = Vec::new();
        for item in std::slice::from_raw_parts(ptr, count as usize) {
            if item.szName.is_null() || item.FmtValue.CStatus > 1 {
                continue;
            }
            let value = item.FmtValue.Anonymous.doubleValue;
            if !value.is_finite() || value < 0.0 {
                continue;
            }
            let mut len = 0;
            while len < 2048 && *item.szName.add(len) != 0 {
                len += 1;
            }
            out.push((
                String::from_utf16_lossy(std::slice::from_raw_parts(item.szName, len)),
                value,
            ));
        }
        out
    }
}
impl Counters {
    pub fn open() -> Option<Self> {
        unsafe {
            let mut query = null_mut();
            if PdhOpenQueryW(std::ptr::null(), 0, &mut query) != 0 {
                return None;
            }
            let add = |path: &str| {
                let wide: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
                let mut counter = null_mut();
                if PdhAddEnglishCounterW(query, wide.as_ptr(), 0, &mut counter) == 0 {
                    Some(counter)
                } else {
                    None
                }
            };
            let Some(counter) = add(r"\GPU Engine(*)\Utilization Percentage") else {
                PdhCloseQuery(query);
                return None;
            };
            let dedicated = add(r"\GPU Adapter Memory(*)\Dedicated Usage");
            let shared = add(r"\GPU Adapter Memory(*)\Shared Usage");
            PdhCollectQueryData(query);
            Some(Self {
                query,
                counter,
                dedicated,
                shared,
            })
        }
    }
    pub fn read(&self) -> GpuRead {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return GpuRead::default();
            }
        }
        let mut result = GpuRead::default();
        let mut engines = HashMap::<String, f64>::new();
        let mut proc_engines = HashMap::<(u32, String), f64>::new();
        for (name, value) in counter_values(self.counter) {
            let Some((prefix, engine)) = name.split_once("_luid_") else {
                continue;
            };
            let Some(pid) = prefix
                .strip_prefix("pid_")
                .and_then(|v| v.parse::<u32>().ok())
            else {
                continue;
            };
            *engines.entry(engine.to_string()).or_default() += value;
            *proc_engines.entry((pid, engine.to_string())).or_default() += value;
        }
        for ((pid, _), v) in proc_engines {
            let entry = result.processes.entry(pid).or_default();
            *entry = entry.max(v.min(100.0));
        }
        for (engine, value) in engines {
            result.peak = Some(result.peak.unwrap_or(0.0).max(value.min(100.0)));
            if let Some(luid) = crate::dxgi::counter_luid(&format!("luid_{engine}")) {
                let entry = result.adapters.entry(luid).or_default();
                *entry = entry.max(value.min(100.0));
            }
        }
        for (counter, target) in [
            (self.dedicated, &mut result.dedicated),
            (self.shared, &mut result.shared),
        ] {
            if let Some(counter) = counter {
                for (name, value) in counter_values(counter) {
                    if let Some(luid) = crate::dxgi::counter_luid(&name) {
                        target.insert(luid, value as u64);
                    }
                }
            }
        }
        result
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
