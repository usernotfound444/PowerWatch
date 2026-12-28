use crate::model::Gpu;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};

pub fn adapters() -> Vec<Gpu> {
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return Vec::new();
        };
        let mut result = Vec::new();
        for index in 0..32 {
            let Ok(adapter) = factory.EnumAdapters1(index) else {
                break;
            };
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if desc.Flags & 2 != 0 {
                continue;
            }
            let end = desc
                .Description
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..end]);
            let vendor = match desc.VendorId {
                0x10de => "NVIDIA",
                0x8086 => "Intel",
                0x1002 | 0x1022 => "AMD",
                _ => "Other",
            };
            let luid = format!(
                "0x{:08x}_0x{:08x}",
                desc.AdapterLuid.HighPart as u32, desc.AdapterLuid.LowPart
            );
            result.push(Gpu {
                name,
                vendor: vendor.into(),
                adapter_luid: Some(luid),
                memory_total: if desc.DedicatedVideoMemory > 0 {
                    Some(desc.DedicatedVideoMemory as u64)
                } else {
                    None
                },
                ..Default::default()
            });
        }
        result
    }
}

pub fn counter_luid(instance: &str) -> Option<String> {
    let lower = instance.to_ascii_lowercase();
    let start = lower.find("luid_")? + 5;
    let end = lower[start..].find("_phys_")? + start;
    Some(lower[start..end].to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_counter_names() {
        assert_eq!(
            counter_luid("pid_22_luid_0x00000000_0x00AB1234_phys_0_eng_1"),
            Some("0x00000000_0x00ab1234".into())
        );
        assert_eq!(counter_luid("unavailable"), None);
    }
}
