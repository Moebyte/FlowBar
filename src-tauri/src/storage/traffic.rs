use crate::config::AppConfig;
use chrono::{Duration, Local};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DailyTraffic {
    pub date: String,
    pub upload_bytes: u64,
    pub download_bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrafficSummary {
    pub today_upload: u64,
    pub today_download: u64,
    pub month_upload: u64,
    pub month_download: u64,
    pub total_upload: u64,
    pub total_download: u64,
    pub daily_records: Vec<DailyTraffic>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct TrafficFile {
    days: BTreeMap<String, (u64, u64)>,
}

pub struct TrafficStore {
    path: PathBuf,
    days: BTreeMap<String, (u64, u64)>,
    dirty: bool,
}

const MAX_TRAFFIC_RETENTION_DAYS: i64 = 400;

impl TrafficStore {
    pub fn load() -> Self {
        let path = AppConfig::data_dir().join("traffic_history.json");
        let days = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<TrafficFile>(&s).ok())
            .map(|f| f.days)
            .unwrap_or_default();

        let mut store = Self {
            path,
            days,
            dirty: false,
        };
        store.prune_old_days();
        store
    }

    fn prune_old_days(&mut self) {
        let cutoff = (Local::now().date_naive() - Duration::days(MAX_TRAFFIC_RETENTION_DAYS))
            .format("%Y-%m-%d")
            .to_string();
        let before = self.days.len();
        self.days.retain(|day, _| day.as_str() >= cutoff.as_str());
        if self.days.len() != before {
            self.dirty = true;
        }
    }

    pub fn today_totals(&self) -> (u64, u64) {
        let today = Local::now().format("%Y-%m-%d").to_string();
        self.days.get(&today).copied().unwrap_or((0, 0))
    }

    pub fn record_delta(&mut self, up_delta: u64, down_delta: u64) {
        if up_delta == 0 && down_delta == 0 {
            return;
        }
        let today = Local::now().format("%Y-%m-%d").to_string();
        let is_new_day = !self.days.contains_key(&today);
        let entry = self.days.entry(today).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(up_delta);
        entry.1 = entry.1.saturating_add(down_delta);
        self.dirty = true;
        if is_new_day {
            self.prune_old_days();
        }
    }

    pub fn flush_if_dirty(&mut self) -> Result<(), String> {
        if !self.dirty {
            return Ok(());
        }
        self.save_now()
    }

    pub fn save_now(&mut self) -> Result<(), String> {
        let file = TrafficFile {
            days: self.days.clone(),
        };
        let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())?;
        self.dirty = false;
        Ok(())
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.days.clear();
        self.dirty = true;
        self.save_now()
    }

    pub fn summary(&self, last_n_days: i64) -> TrafficSummary {
        let now = Local::now().date_naive();
        let today_key = now.format("%Y-%m-%d").to_string();
        let month_prefix = now.format("%Y-%m-").to_string();

        let (today_upload, today_download) = self.days.get(&today_key).copied().unwrap_or((0, 0));

        let mut month_upload = 0u64;
        let mut month_download = 0u64;
        let mut total_upload = 0u64;
        let mut total_download = 0u64;

        for (day, &(up, down)) in &self.days {
            total_upload = total_upload.saturating_add(up);
            total_download = total_download.saturating_add(down);
            if day.starts_with(&month_prefix) {
                month_upload = month_upload.saturating_add(up);
                month_download = month_download.saturating_add(down);
            }
        }

        let n = last_n_days.clamp(7, 90);
        let mut daily_records = Vec::with_capacity(n as usize);
        for offset in (0..n).rev() {
            let d = now - Duration::days(offset);
            let key = d.format("%Y-%m-%d").to_string();
            let (up, down) = self.days.get(&key).copied().unwrap_or((0, 0));
            daily_records.push(DailyTraffic {
                date: key,
                upload_bytes: up,
                download_bytes: down,
            });
        }

        TrafficSummary {
            today_upload,
            today_download,
            month_upload,
            month_download,
            total_upload,
            total_download,
            daily_records,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_traffic_summary() {
        let mut store = TrafficStore {
            path: PathBuf::from("test_unused.json"),
            days: BTreeMap::new(),
            dirty: false,
        };
        store.record_delta(1024, 2048);
        store.record_delta(512, 1024);
        let summary = store.summary(7);
        assert_eq!(summary.today_upload, 1536);
        assert_eq!(summary.today_download, 3072);
        assert_eq!(summary.daily_records.len(), 7);
        assert_eq!(summary.daily_records.last().unwrap().download_bytes, 3072);
    }
}
