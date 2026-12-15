use openrecover_core::{OpenRecoverError, Result};
use serde::{Deserialize, Serialize};
use std::{
    env,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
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
    pub shared_media_access: bool,
    pub sd_card_access: bool,
    pub raw_internal_access: bool,
    pub root_access: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub device_id: String,
    pub manufacturer: Option<String>,
    pub model: Option<String>,
    pub codename: Option<String>,
    pub android_version: Option<String>,
    pub api_level: Option<u32>,
    pub build_fingerprint: Option<String>,
    pub security_patch_level: Option<String>,
    pub architectures: Vec<String>,
    pub usb_state: Option<String>,
    pub adb_authorized: bool,
    pub connection_status: DeviceConnectionStatus,
    pub storage: Vec<StorageVolume>,
    pub capabilities: DeviceCapabilities,
}
pub trait AdbRunner {
    fn run(&self, args: &[&str]) -> Result<String>;
}
pub struct SystemAdb {
    executable: PathBuf,
    timeout: Duration,
}
impl SystemAdb {
    pub fn discover() -> Result<Self> {
        for candidate in Self::candidate_executables() {
            if candidate.is_file() {
                return Ok(Self {
                    executable: candidate,
                    timeout: Duration::from_secs(30),
                });
            }
        }
        Err(OpenRecoverError::ExternalTool(
            "adb executable not found on PATH or standard Android SDK locations; install Android SDK Platform-Tools".into(),
        ))
    }
    pub fn from_path(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        let names = if cfg!(windows) {
            ["adb.exe", "adb"]
        } else {
            ["adb", "adb"]
        };
        if path.is_file() {
            return Ok(Self {
                executable: path,
                timeout: Duration::from_secs(30),
            });
        }
        for name in names {
            let candidate = path.join(name);
            if candidate.is_file() {
                return Ok(Self {
                    executable: candidate,
                    timeout: Duration::from_secs(30),
                });
            }
        }
        Err(OpenRecoverError::ExternalTool(format!(
            "adb executable not found at {}",
            path.display()
        )))
    }
    fn candidate_executables() -> Vec<PathBuf> {
        let names = if cfg!(windows) {
            ["adb.exe", "adb"]
        } else {
            ["adb", "adb"]
        };
        let mut candidates = Vec::new();
        if let Some(custom) = env::var_os("OPENRECOVER_ADB_PATH") {
            let custom_path = PathBuf::from(custom);
            candidates.push(custom_path.clone());
            for name in names {
                candidates.push(custom_path.join(name));
            }
        }
        let mut directories: Vec<PathBuf> =
            env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
        for sdk_var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
            if let Some(root) = env::var_os(sdk_var) {
                directories.push(PathBuf::from(root).join("platform-tools"));
            }
        }
        if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
            directories.push(
                PathBuf::from(local_app_data)
                    .join("Android")
                    .join("Sdk")
                    .join("platform-tools"),
            );
        }
        if let Some(user_profile) = env::var_os("USERPROFILE") {
            let profile = PathBuf::from(user_profile);
            directories.push(
                profile
                    .join("AppData")
                    .join("Local")
                    .join("Android")
                    .join("Sdk")
                    .join("platform-tools"),
            );
            directories.push(profile.join("Android").join("Sdk").join("platform-tools"));
        }
        if let Some(home) = env::var_os("HOME") {
            let home_dir = PathBuf::from(home);
            directories.push(home_dir.join("Android").join("Sdk").join("platform-tools"));
            directories.push(
                home_dir
                    .join("Library")
                    .join("Android")
                    .join("sdk")
                    .join("platform-tools"),
            );
        }
        if cfg!(windows) {
            for dir in [
                r"C:\Android\platform-tools",
                r"C:\Android\Sdk\platform-tools",
                r"C:\platform-tools",
                r"C:\Program Files\Android\platform-tools",
                r"C:\Program Files (x86)\Android\platform-tools",
                r"D:\Android\platform-tools",
                r"D:\platform-tools",
                r"E:\Android\platform-tools",
                r"E:\platform-tools",
            ] {
                directories.push(PathBuf::from(dir));
            }
        } else {
            for dir in [
                "/opt/android-sdk/platform-tools",
                "/usr/lib/android-sdk/platform-tools",
                "/usr/local/bin",
            ] {
                directories.push(PathBuf::from(dir));
            }
        }
        for directory in directories {
            for name in names {
                candidates.push(directory.join(name));
            }
        }
        candidates
    }
    pub fn executable_path(&self) -> &std::path::Path {
        &self.executable
    }
    pub fn version(&self) -> Result<String> {
        self.run(&["version"])
    }
    pub fn pull(&self, serial: &str, remote: &str, local: &std::path::Path) -> Result<()> {
        let local = local.to_str().ok_or_else(|| {
            OpenRecoverError::InvalidInput(
                "local acquisition path is not valid UTF-8 for adb".into(),
            )
        })?;
        self.run(&["-s", serial, "pull", "--", remote, local])
            .map(|_| ())
    }
}
impl AdbRunner for SystemAdb {
    fn run(&self, args: &[&str]) -> Result<String> {
        let mut child = Command::new(&self.executable)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| OpenRecoverError::ExternalTool(format!("cannot execute adb: {e}")))?;
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let out_thread = thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stdout.take(1024 * 1024).read_to_end(&mut bytes);
            bytes
        });
        let err_thread = thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stderr.take(1024 * 1024).read_to_end(&mut bytes);
            bytes
        });
        let start = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if start.elapsed() >= self.timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(OpenRecoverError::ExternalTool(format!(
                    "adb command timed out after {} ms",
                    self.timeout.as_millis()
                )));
            }
            thread::sleep(Duration::from_millis(25));
        };
        let stdout = out_thread.join().unwrap_or_default();
        let stderr = err_thread.join().unwrap_or_default();
        if !status.success() {
            return Err(OpenRecoverError::ExternalTool(format!(
                "adb exited with {status}: {}",
                String::from_utf8_lossy(&stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&stdout).into_owned())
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
pub fn parse_df(output: &str) -> Vec<StorageVolume> {
    output
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() < 6 || !fields[1].chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let path = fields.last()?.to_string();
            if !path.starts_with("/storage/") {
                return None;
            }
            let capacity = fields[1].parse::<u64>().ok()?.checked_mul(1024);
            let available = fields[3].parse::<u64>().ok()?.checked_mul(1024);
            Some(StorageVolume {
                path,
                capacity_bytes: capacity,
                available_bytes: available,
                accessible: true,
            })
        })
        .collect()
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
            let storage = if authorized {
                r.run(&["-s", &id, "shell", "df", "-k", "/storage"])
                    .ok()
                    .map(|s| parse_df(&s))
                    .unwrap_or_default()
            } else {
                vec![]
            };
            let sd_card = storage.iter().any(|volume| {
                !volume.path.contains("/emulated") && !volume.path.ends_with("/self")
            });
            let shared_media = storage
                .iter()
                .any(|volume| volume.path.contains("/emulated"));
            DeviceInfo {
                manufacturer: authorized
                    .then(|| prop(r, &id, "ro.product.manufacturer"))
                    .flatten(),
                model: authorized
                    .then(|| prop(r, &id, "ro.product.model"))
                    .flatten(),
                codename: authorized
                    .then(|| prop(r, &id, "ro.product.device"))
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
                architectures: authorized
                    .then(|| prop(r, &id, "ro.product.cpu.abilist"))
                    .flatten()
                    .map(|value| value.split(',').map(str::to_owned).collect())
                    .unwrap_or_default(),
                usb_state: authorized.then(|| prop(r, &id, "sys.usb.state")).flatten(),
                adb_authorized: authorized,
                connection_status: status,
                storage,
                capabilities: DeviceCapabilities {
                    logical_acquisition: authorized,
                    shared_media_access: shared_media,
                    sd_card_access: sd_card,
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
    #[test]
    fn parses_storage_without_hardcoded_capacity() {
        let volumes = parse_df(
            "Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/fuse 100000 40000 60000 40% /storage/emulated\n/dev/block/vold 200000 50000 150000 25% /storage/1234-5678\n",
        );
        assert_eq!(volumes.len(), 2);
        assert_eq!(volumes[1].capacity_bytes, Some(204800000));
    }
    struct MockAdb;
    impl AdbRunner for MockAdb {
        fn run(&self, args: &[&str]) -> Result<String> {
            let joined = args.join(" ");
            let value = match joined.as_str() {
                "devices -l" => {
                    "List of devices attached\nauthorized device product:x\nlocked unauthorized\noff offline\n"
                }
                "-s authorized shell id -u" => "2000\n",
                "-s authorized shell getprop ro.product.manufacturer" => "ExampleCorp\n",
                "-s authorized shell getprop ro.product.model" => "Model X\n",
                "-s authorized shell getprop ro.product.device" => "codename\n",
                "-s authorized shell getprop ro.build.version.release" => "14\n",
                "-s authorized shell getprop ro.build.version.sdk" => "34\n",
                "-s authorized shell getprop ro.build.fingerprint" => "example/fingerprint\n",
                "-s authorized shell getprop ro.build.version.security_patch" => "2026-10-01\n",
                "-s authorized shell getprop ro.product.cpu.abilist" => "arm64-v8a,armeabi-v7a\n",
                "-s authorized shell getprop sys.usb.state" => "mtp,adb\n",
                "-s authorized shell df -k /storage" => {
                    "Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/fuse 100 40 60 40% /storage/emulated\n"
                }
                _ => {
                    return Err(OpenRecoverError::ExternalTool(format!(
                        "unexpected mock call: {joined}"
                    )));
                }
            };
            Ok(value.into())
        }
    }
    #[test]
    fn inspects_authorized_unauthorized_and_offline_devices() {
        let devices = inspect(&MockAdb).unwrap();
        assert_eq!(devices.len(), 3);
        let device = &devices[0];
        assert_eq!(device.codename.as_deref(), Some("codename"));
        assert_eq!(device.api_level, Some(34));
        assert!(device.capabilities.shared_media_access);
        assert!(!device.capabilities.raw_internal_access);
        assert!(!devices[1].adb_authorized);
        assert_eq!(
            devices[2].connection_status,
            DeviceConnectionStatus::Offline
        );
    }
    #[test]
    fn resolves_adb_from_directory_or_file() {
        let dir = tempfile::tempdir().unwrap();
        let binary_name = if cfg!(windows) { "adb.exe" } else { "adb" };
        let binary = dir.path().join(binary_name);
        std::fs::write(&binary, b"stub").unwrap();
        let from_dir = SystemAdb::from_path(dir.path()).unwrap();
        assert_eq!(from_dir.executable_path(), binary.as_path());
        let from_file = SystemAdb::from_path(&binary).unwrap();
        assert_eq!(from_file.executable_path(), binary.as_path());
    }
}
