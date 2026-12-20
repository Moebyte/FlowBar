use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkAdapterInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub is_physical: bool,
    pub is_up: bool,
    pub in_octets: u64,
    pub out_octets: u64,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkSample {
    pub upload_bps: f64,
    pub download_bps: f64,
    pub delta_up_bytes: u64,
    pub delta_down_bytes: u64,
    pub active_adapter_name: String,
    pub adapters: Vec<NetworkAdapterInfo>,
}

pub struct NetworkMonitor {
    prev_bytes: HashMap<String, (u64, u64)>,
    prev_time: Option<Instant>,
}

impl NetworkMonitor {
    pub fn new() -> Self {
        Self {
            prev_bytes: HashMap::new(),
            prev_time: None,
        }
    }

    pub fn sample(&mut self, selected_id: Option<&str>) -> NetworkSample {
        let adapters = enumerate_adapters();
        let now = Instant::now();
        let elapsed = self
            .prev_time
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.0);

        // Sleep / hibernate / resume guard: if the gap exceeds 15s, refresh the baseline
        // counters without recording a potentially bogus spike into historical traffic.
        let valid_window = is_valid_sample_window(elapsed);
        let max_sane_delta = (elapsed.max(1.0) * 10_000_000_000.0) as u64; // 10 GB/s ceiling

        let mut total_delta_up = 0u64;
        let mut total_delta_down = 0u64;
        let mut active_names: Vec<String> = Vec::new();

        for adapter in &adapters {
            let prev = if let Some(entry) = self.prev_bytes.get_mut(&adapter.id) {
                let old = *entry;
                *entry = (adapter.in_octets, adapter.out_octets);
                Some(old)
            } else {
                self.prev_bytes
                    .insert(adapter.id.clone(), (adapter.in_octets, adapter.out_octets));
                None
            };

            let include = match selected_id {
                Some(id) if !id.is_empty() => adapter.id == id,
                _ => adapter.is_physical && adapter.is_up,
            };

            if include {
                if !adapter.name.is_empty() {
                    active_names.push(adapter.name.clone());
                }
                if let Some((prev_in, prev_out)) = prev {
                    if valid_window {
                        // Guard against counter resets / interface re-init after sleep
                        let d_down = adapter.in_octets.saturating_sub(prev_in);
                        let d_up = adapter.out_octets.saturating_sub(prev_out);
                        if d_down < max_sane_delta {
                            total_delta_down = total_delta_down.saturating_add(d_down);
                        }
                        if d_up < max_sane_delta {
                            total_delta_up = total_delta_up.saturating_add(d_up);
                        }
                    }
                }
            }
        }

        // Prune disappeared virtual/VPN/USB adapters so prev_bytes stays bounded
        if self.prev_bytes.len() > adapters.len() {
            self.prev_bytes
                .retain(|id, _| adapters.iter().any(|a| &a.id == id));
        }

        // If user selected Auto and no physical adapter was found, fallback to any active adapter
        if selected_id.is_none() && active_names.is_empty() && valid_window {
            for adapter in &adapters {
                if adapter.is_up {
                    active_names.push(adapter.name.clone());
                    break;
                }
            }
        }

        self.prev_time = Some(now);

        let (upload_bps, download_bps) = if valid_window {
            (
                total_delta_up as f64 / elapsed,
                total_delta_down as f64 / elapsed,
            )
        } else {
            (0.0, 0.0)
        };

        let active_adapter_name = if let Some(id) = selected_id {
            adapters
                .iter()
                .find(|a| a.id == id)
                .map(|a| a.name.clone())
                .unwrap_or_else(|| "未找到指定网卡".to_string())
        } else if active_names.is_empty() {
            "无活跃连接".to_string()
        } else if active_names.len() == 1 {
            active_names[0].clone()
        } else {
            format!("自动 ({} 张活跃网卡)", active_names.len())
        };

        NetworkSample {
            upload_bps,
            download_bps,
            delta_up_bytes: total_delta_up,
            delta_down_bytes: total_delta_down,
            active_adapter_name,
            adapters,
        }
    }
}

#[cfg(windows)]
fn enumerate_adapters() -> Vec<NetworkAdapterInfo> {
    use windows::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
    };
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

    const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
    const IF_TYPE_TUNNEL: u32 = 131;

    let mut result = Vec::new();
    unsafe {
        let mut table_ptr: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        if GetIfTable2(&mut table_ptr).is_err() || table_ptr.is_null() {
            return result;
        }

        let count = (*table_ptr).NumEntries as usize;
        let rows: &[MIB_IF_ROW2] =
            std::slice::from_raw_parts((*table_ptr).Table.as_ptr(), count);

        for row in rows {
            // Skip loopback & filter drivers (bit 1 = FilterInterface)
            let flags = row.InterfaceAndOperStatusFlags._bitfield;
            let is_hardware = (flags & 0x01) != 0;
            let is_filter = (flags & 0x02) != 0;
            let connector_present = (flags & 0x04) != 0;

            if is_filter || row.Type == IF_TYPE_SOFTWARE_LOOPBACK {
                continue;
            }

            let is_up = row.OperStatus == IfOperStatusUp;
            let is_physical = is_hardware
                && connector_present
                && row.Type != IF_TYPE_TUNNEL
                && row.PhysicalAddressLength > 0;

            // Keep all physical adapters, plus active virtual/VPN adapters that have traffic or are Up
            if !is_physical && !is_up {
                continue;
            }

            let alias = utf16_slice_to_string(&row.Alias);
            let description = utf16_slice_to_string(&row.Description);

            // Skip noisy Windows pseudo-interfaces that never carry user traffic
            let desc_lower = description.to_lowercase();
            if !is_physical
                && (desc_lower.contains("wan miniport")
                    || desc_lower.contains("qos packet")
                    || desc_lower.contains("wfp ")
                    || desc_lower.contains("kernel debug"))
            {
                continue;
            }

            let id = format!("{}", row.InterfaceLuid.Value);
            let name = if alias.is_empty() {
                description.clone()
            } else {
                alias
            };

            result.push(NetworkAdapterInfo {
                id,
                name,
                description,
                is_physical,
                is_up,
                in_octets: row.InOctets,
                out_octets: row.OutOctets,
            });
        }

        FreeMibTable(table_ptr as *const _);
    }

    // Sort: physical & up first, then physical, then virtual
    result.sort_by(|a, b| {
        b.is_physical
            .cmp(&a.is_physical)
            .then_with(|| b.is_up.cmp(&a.is_up))
            .then_with(|| a.name.cmp(&b.name))
    });
    result
}

#[cfg(not(windows))]
fn enumerate_adapters() -> Vec<NetworkAdapterInfo> {
    Vec::new()
}

fn utf16_slice_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end]).trim().to_string()
}

fn is_valid_sample_window(elapsed_secs: f64) -> bool {
    elapsed_secs > 0.05 && elapsed_secs <= 15.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sleep_resume_window_guard() {
        assert!(!is_valid_sample_window(0.0));
        assert!(is_valid_sample_window(1.0));
        assert!(is_valid_sample_window(5.0));
        // Long sleep/hibernate gap (> 15s) must discard bogus delta
        assert!(!is_valid_sample_window(45.0));
    }
}
