use crate::{engine, model::*};
use std::{
    ffi::c_void,
    mem::{size_of, zeroed},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::DeviceAndDriverInstallation::*,
        Foundation::{CloseHandle, LocalFree, GENERIC_READ, HANDLE, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
        System::{Power::*, IO::DeviceIoControl},
    },
};

struct Device(HANDLE);
impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct DeviceSet(HDEVINFO);
impl Drop for DeviceSet {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}

unsafe fn ioctl<I, O: Default>(handle: HANDLE, code: u32, input: &I) -> Option<O> {
    let mut output = O::default();
    let mut returned = 0;
    let ok = DeviceIoControl(
        handle,
        code,
        input as *const I as *const c_void,
        size_of::<I>() as u32,
        &mut output as *mut O as *mut c_void,
        size_of::<O>() as u32,
        &mut returned,
        null_mut(),
    );
    if ok != 0 && returned as usize >= size_of::<O>() {
        Some(output)
    } else {
        None
    }
}

unsafe fn query_text(handle: HANDLE, tag: u32, level: i32) -> Option<String> {
    let input = BATTERY_QUERY_INFORMATION {
        BatteryTag: tag,
        InformationLevel: level,
        AtRate: 0,
    };
    let mut buf = [0u16; 256];
    let mut returned = 0;
    if DeviceIoControl(
        handle,
        IOCTL_BATTERY_QUERY_INFORMATION,
        &input as *const _ as *const c_void,
        size_of::<BATTERY_QUERY_INFORMATION>() as u32,
        buf.as_mut_ptr() as *mut c_void,
        size_of::<[u16; 256]>() as u32,
        &mut returned,
        null_mut(),
    ) == 0
    {
        return None;
    }
    let end = buf.iter().position(|v| *v == 0).unwrap_or(buf.len());
    let value = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

pub fn battery_status() -> (Option<bool>, Option<f64>, Vec<Battery>) {
    unsafe {
        let mut status: SYSTEM_POWER_STATUS = zeroed();
        let (ac, pct) = if GetSystemPowerStatus(&mut status) != 0 {
            (
                match status.ACLineStatus {
                    0 => Some(false),
                    1 => Some(true),
                    _ => None,
                },
                if status.BatteryLifePercent <= 100 && status.BatteryFlag != 128 {
                    Some(status.BatteryLifePercent as f64)
                } else {
                    None
                },
            )
        } else {
            (None, None)
        };
        let guid = GUID::from_u128(0x72631e54_78a4_11d0_bcf7_00aa00b7b32a);
        let raw = SetupDiGetClassDevsW(
            &guid,
            null(),
            null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if raw == -1 {
            return (ac, pct, Vec::new());
        }
        let set = DeviceSet(raw);
        let mut batteries = Vec::new();
        for index in 0..32 {
            let mut iface: SP_DEVICE_INTERFACE_DATA = zeroed();
            iface.cbSize = size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set.0, null(), &guid, index, &mut iface) == 0 {
                break;
            }
            let mut needed = 0;
            SetupDiGetDeviceInterfaceDetailW(set.0, &iface, null_mut(), 0, &mut needed, null_mut());
            if !(8..=65536).contains(&needed) {
                continue;
            }
            let mut storage = vec![0u64; (needed as usize).div_ceil(8)];
            let detail = storage.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(
                set.0,
                &iface,
                detail,
                needed,
                null_mut(),
                null_mut(),
            ) == 0
            {
                continue;
            }
            let path = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let handle = CreateFileW(
                path,
                GENERIC_READ,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            );
            if handle == INVALID_HANDLE_VALUE {
                continue;
            }
            let device = Device(handle);
            let Some(tag): Option<u32> = ioctl(device.0, IOCTL_BATTERY_QUERY_TAG, &0u32) else {
                continue;
            };
            if tag == 0 {
                continue;
            }
            let query = BATTERY_QUERY_INFORMATION {
                BatteryTag: tag,
                InformationLevel: BatteryInformation,
                AtRate: 0,
            };
            let Some(info): Option<BATTERY_INFORMATION> =
                ioctl(device.0, IOCTL_BATTERY_QUERY_INFORMATION, &query)
            else {
                continue;
            };
            if info.Capabilities & BATTERY_SYSTEM_BATTERY == 0 {
                continue;
            }
            let wait = BATTERY_WAIT_STATUS {
                BatteryTag: tag,
                Timeout: 0,
                PowerState: 0,
                LowCapacity: 0,
                HighCapacity: 0,
            };
            let state: Option<BATTERY_STATUS> = ioctl(device.0, IOCTL_BATTERY_QUERY_STATUS, &wait);
            let relative = info.Capabilities & BATTERY_CAPACITY_RELATIVE != 0;
            let capacity = |v: u32| {
                if !relative && v != 0 && v != BATTERY_UNKNOWN_CAPACITY {
                    Some(v as f64)
                } else {
                    None
                }
            };
            let chemistry = String::from_utf8_lossy(&info.Chemistry)
                .trim_matches(char::from(0))
                .trim()
                .to_string();
            let rate = state.and_then(|v| {
                if !relative && v.Rate != i32::MIN {
                    Some(v.Rate as f64 / 1000.0)
                } else {
                    None
                }
            });
            let temp_query = BATTERY_QUERY_INFORMATION {
                BatteryTag: tag,
                InformationLevel: BatteryTemperature,
                AtRate: 0,
            };
            let temp: Option<u32> = ioctl(device.0, IOCTL_BATTERY_QUERY_INFORMATION, &temp_query);
            batteries.push(Battery {
                name: format!("Battery {}", batteries.len() + 1),
                manufacturer: query_text(device.0, tag, BatteryManufactureName),
                chemistry: if chemistry.is_empty() {
                    None
                } else {
                    Some(chemistry)
                },
                charging: state.is_some_and(|v| v.PowerState & BATTERY_CHARGING != 0),
                discharging: state.is_some_and(|v| v.PowerState & BATTERY_DISCHARGING != 0),
                design_mwh: capacity(info.DesignedCapacity),
                full_mwh: capacity(info.FullChargedCapacity),
                remaining_mwh: state.and_then(|v| {
                    if !relative && v.Capacity != BATTERY_UNKNOWN_CAPACITY {
                        Some(v.Capacity as f64)
                    } else {
                        None
                    }
                }),
                health_pct: if relative {
                    None
                } else {
                    engine::health_pct(info.FullChargedCapacity, info.DesignedCapacity)
                },
                rate_w: rate,
                voltage_mv: state.and_then(|v| {
                    if v.Voltage != BATTERY_UNKNOWN_VOLTAGE && v.Voltage > 0 {
                        Some(v.Voltage)
                    } else {
                        None
                    }
                }),
                cycles: if info.CycleCount > 0 && info.CycleCount != u32::MAX {
                    Some(info.CycleCount)
                } else {
                    None
                },
                temperature_c: temp
                    .filter(|v| *v > 2000 && *v < 4000)
                    .map(|v| v as f64 / 10.0 - 273.15),
            });
        }
        (ac, pct, batteries)
    }
}

fn friendly_name(guid: *const GUID) -> Option<String> {
    unsafe {
        let mut size = 0;
        PowerReadFriendlyName(null_mut(), guid, null(), null(), null_mut(), &mut size);
        if size == 0 || size > 4096 {
            return None;
        }
        let mut buf = vec![0u16; (size as usize).div_ceil(2)];
        if PowerReadFriendlyName(
            null_mut(),
            guid,
            null(),
            null(),
            buf.as_mut_ptr() as *mut u8,
            &mut size,
        ) != 0
        {
            return None;
        }
        let end = buf.iter().position(|v| *v == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}
pub fn power_plans() -> (Option<String>, Vec<String>) {
    unsafe {
        let mut active = null_mut();
        let name = if PowerGetActiveScheme(null_mut(), &mut active) == 0 && !active.is_null() {
            let result = friendly_name(active);
            LocalFree(active as *mut c_void);
            result
        } else {
            None
        };
        let mut plans = Vec::new();
        for index in 0..32 {
            let mut guid: GUID = zeroed();
            let mut size = size_of::<GUID>() as u32;
            if PowerEnumerate(
                null_mut(),
                null(),
                null(),
                16,
                index,
                &mut guid as *mut _ as *mut u8,
                &mut size,
            ) != 0
            {
                break;
            }
            if let Some(value) = friendly_name(&guid) {
                plans.push(value);
            }
        }
        (name, plans)
    }
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct ExtraInventory {
    pub os: String,
    pub form_factor: String,
    pub gpus: Vec<Gpu>,
    pub drives: Vec<Drive>,
    pub sleep_events: Vec<crate::db::SleepEvent>,
    pub brightness_pct: Option<f64>,
    pub sampled_at: Option<i64>,
}

// Windows PowerShell expects an encoded command to contain UTF-16LE.
fn encoded_powershell(script: &str) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let value = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        encoded.push(ALPHABET[((value >> 18) & 63) as usize] as char);
        encoded.push(ALPHABET[((value >> 12) & 63) as usize] as char);
        encoded.push(if chunk.len() > 1 {
            ALPHABET[((value >> 6) & 63) as usize] as char
        } else {
            '='
        });
        encoded.push(if chunk.len() > 2 {
            ALPHABET[(value & 63) as usize] as char
        } else {
            '='
        });
    }
    encoded
}

pub fn inventory() -> Option<ExtraInventory> {
    use std::{
        io::Read,
        os::windows::io::AsRawHandle,
        process::Stdio,
        time::{Duration, Instant},
    };
    use windows_sys::Win32::System::JobObjects::*;
    let root = std::env::var_os("SystemRoot").map(PathBuf::from)?;
    let exe = root
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    let command = encoded_powershell(include_str!("inventory.ps1"));
    let mut child = Command::new(exe)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &command,
        ])
        .creation_flags(0x08000000)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // Closing this job also terminates the inventory helper if PowerWatch exits.
    let job = unsafe {
        let handle = CreateJobObjectW(null(), null());
        if handle.is_null() {
            None
        } else {
            let job = Device(handle);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                &limits as *const _ as *const c_void,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            ) != 0
                && AssignProcessToJobObject(job.0, child.as_raw_handle() as HANDLE) != 0
            {
                Some(job)
            } else {
                None
            }
        }
    };
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .by_ref()
            .take(2 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if start.elapsed() < Duration::from_secs(45) => {
                std::thread::sleep(Duration::from_millis(100))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    drop(job);
    let bytes = reader.join().ok()??;
    if !status.is_some_and(|s| s.success()) || bytes.len() > 2 * 1024 * 1024 {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

pub fn performance() -> (Option<u64>, Option<u64>, Option<u64>, Option<u32>) {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetPerformanceInfo, PERFORMANCE_INFORMATION,
    };
    unsafe {
        let mut p = PERFORMANCE_INFORMATION {
            cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
            ..Default::default()
        };
        if K32GetPerformanceInfo(&mut p, p.cb) == 0 {
            return (None, None, None, None);
        }
        let bytes = |pages: usize| (pages as u64).checked_mul(p.PageSize as u64);
        (
            bytes(p.CommitTotal),
            bytes(p.CommitLimit),
            bytes(p.SystemCache),
            Some(p.ThreadCount),
        )
    }
}

pub fn cpu_times() -> Option<(u64, u64, u64)> {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    unsafe {
        let (mut idle, mut kernel, mut user): (FILETIME, FILETIME, FILETIME) =
            (zeroed(), zeroed(), zeroed());
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
            return None;
        }
        let value = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
        Some((value(idle), value(kernel), value(user)))
    }
}

pub fn set_startup(enabled: bool) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::*;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
    let key_path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let value_name = wide("PowerWatch");
    unsafe {
        let mut key = null_mut();
        let result = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_path.as_ptr(),
            0,
            null_mut(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        );
        if result != 0 {
            return Err(format!("Unable to open startup settings ({result})"));
        }
        let result = if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string());
            match exe {
                Ok(exe) => {
                    let data = wide(&format!("\"{}\" --startup", exe.display()));
                    RegSetValueExW(
                        key,
                        value_name.as_ptr(),
                        0,
                        REG_SZ,
                        data.as_ptr() as *const u8,
                        (data.len() * 2) as u32,
                    )
                }
                Err(_) => 1,
            }
        } else {
            let r = RegDeleteValueW(key, value_name.as_ptr());
            if r == 2 {
                0
            } else {
                r
            }
        };
        RegCloseKey(key);
        if result == 0 {
            Ok(())
        } else {
            Err(format!("Unable to update startup settings ({result})"))
        }
    }
}

#[cfg(test)]
mod hardware_tests {
    use super::*;
    #[test]
    fn powershell_encoding_and_partial_inventory() {
        assert_eq!(encoded_powershell("abc"), "YQBiAGMA");
        let inventory: ExtraInventory = serde_json::from_str(
            r#"{"drives":[{"name":"Disk","total":100,"kind":"SSD","mount":"","fileSystem":""}]}"#,
        )
        .unwrap();
        assert_eq!(inventory.drives[0].total, 100);
    }
    #[test]
    #[ignore = "Reads actual Windows hardware and may wake NVIDIA graphics"]
    fn inspect_local_hardware() {
        let (ac, pct, batteries) = battery_status();
        let (plan, plans) = power_plans();
        let extra = inventory().expect("Windows inventory query failed");
        let nvml = crate::gpu::Nvml::open();
        let gpus = nvml
            .as_ref()
            .map(crate::gpu::Nvml::read)
            .unwrap_or_default();
        let counters = crate::gpu::Counters::open();
        std::thread::sleep(std::time::Duration::from_secs(1));
        let engine = counters
            .as_ref()
            .map(crate::gpu::Counters::read)
            .unwrap_or_default()
            .peak;
        println!("HARDWARE ac={ac:?} percentage={pct:?} battery_count={} plan={plan:?} plan_count={} gpu_inventory={} physical_disks={} sleep_events={} nvml_devices={} gpu_engine={engine:?}",
            batteries.len(),plans.len(),extra.gpus.len(),extra.drives.len(),extra.sleep_events.len(),gpus.len());
        for b in batteries {
            println!("BATTERY design_mwh={:?} full_mwh={:?} remaining_mwh={:?} health_pct={:?} rate_w={:?} voltage_mv={:?} cycles={:?} temperature_c={:?} charging={} discharging={}",
                b.design_mwh,b.full_mwh,b.remaining_mwh,b.health_pct,b.rate_w,b.voltage_mv,b.cycles,b.temperature_c,b.charging,b.discharging);
        }
        for g in gpus {
            println!("GPU name={} utilization={:?} temperature_c={:?} power_w={:?} memory_used={:?} memory_total={:?}",
                g.name,g.utilization,g.temperature_c,g.power_w,g.memory_used,g.memory_total);
        }
    }
}
