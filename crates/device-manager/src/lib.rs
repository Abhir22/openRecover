use openrecover_core::{OpenRecoverError, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceConnectionStatus {
    Device,
    Unauthorized,
    Offline,
    Unknown,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageVolume {
    pub path: String,
    pub capacity_bytes: Option<u64>,
    pub available_bytes: Option<u64>,
    pub accessible: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceCapabilities {
    pub logical_acquisition: bool,
    pub sd_card_access: bool,
    pub raw_internal_access: bool,
    pub root_access: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: String,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub android_version: Option<String>,
    pub api_level: Option<u32>,
    pub build_fingerprint: Option<String>,
    pub security_patch_level: Option<String>,
    pub adb_authorized: bool,
    pub connection_status: DeviceConnectionStatus,
    pub storage: Vec<StorageVolume>,
    pub capabilities: DeviceCapabilities,
}
pub trait AdbRunner {
    fn run(&self, args: &[&str]) -> Result<String>;
}
pub struct SystemAdb;
impl AdbRunner for SystemAdb {
    fn run(&self, args: &[&str]) -> Result<String> {
        let o = Command::new("adb")
            .args(args)
            .output()
            .map_err(|e| OpenRecoverError::ExternalTool(format!("cannot execute adb: {e}")))?;
        if !o.status.success() {
            return Err(OpenRecoverError::ExternalTool(
                String::from_utf8_lossy(&o.stderr).into(),
            ));
        }
        Ok(String::from_utf8_lossy(&o.stdout).into())
    }
}
pub fn parse_devices(output: &str) -> Vec<(String, DeviceConnectionStatus)> {
    output
        .lines()
        .skip_while(|l| !l.starts_with("List of devices"))
        .skip(1)
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            let id = p.next()?;
            let state = match p.next()? {
                "device" => DeviceConnectionStatus::Device,
                "unauthorized" => DeviceConnectionStatus::Unauthorized,
                "offline" => DeviceConnectionStatus::Offline,
                _ => DeviceConnectionStatus::Unknown,
            };
            Some((id.into(), state))
        })
        .collect()
}
fn prop<R: AdbRunner>(r: &R, id: &str, key: &str) -> Option<String> {
    r.run(&["-s", id, "shell", "getprop", key])
        .ok()
        .map(|s| s.trim().into())
        .filter(|s: &String| !s.is_empty())
}
pub fn inspect<R: AdbRunner>(r: &R) -> Result<Vec<DeviceInfo>> {
    let list = parse_devices(&r.run(&["devices", "-l"])?);
    Ok(list
        .into_iter()
        .map(|(id, status)| {
            let authorized = status == DeviceConnectionStatus::Device;
            let root = authorized
                && r.run(&["-s", &id, "shell", "id", "-u"])
                    .ok()
                    .is_some_and(|s| s.trim() == "0");
            DeviceInfo {
                manufacturer: authorized
                    .then(|| prop(r, &id, "ro.product.manufacturer"))
                    .flatten(),
                model: authorized
                    .then(|| prop(r, &id, "ro.product.model"))
                    .flatten(),
                android_version: authorized
                    .then(|| prop(r, &id, "ro.build.version.release"))
                    .flatten(),
                api_level: authorized
                    .then(|| prop(r, &id, "ro.build.version.sdk"))
                    .flatten()
                    .and_then(|s| s.parse().ok()),
                build_fingerprint: authorized
                    .then(|| prop(r, &id, "ro.build.fingerprint"))
                    .flatten(),
                security_patch_level: authorized
                    .then(|| prop(r, &id, "ro.build.version.security_patch"))
                    .flatten(),
                adb_authorized: authorized,
                connection_status: status,
                storage: vec![],
                capabilities: DeviceCapabilities {
                    logical_acquisition: authorized,
                    root_access: root,
                    ..Default::default()
                },
                device_id: id,
            }
        })
        .collect())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_states() {
        let d = parse_devices("List of devices attached\nabc device product:x\ndef unauthorized\n");
        assert_eq!(d.len(), 2);
        assert_eq!(d[1].1, DeviceConnectionStatus::Unauthorized)
    }
}
