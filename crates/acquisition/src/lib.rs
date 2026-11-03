use device_manager::{DeviceCapabilities, DeviceInfo};
use openrecover_core::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
#[derive(Debug, Serialize, Deserialize)]
pub struct AcquisitionReport {
    pub method: String,
    pub destination: PathBuf,
    pub source_preserved: bool,
    pub notes: Vec<String>,
}
pub trait AcquisitionProvider {
    fn identify_device(&self) -> Result<DeviceInfo>;
    fn inspect_capabilities(&self) -> Result<DeviceCapabilities>;
    fn acquire(&self, destination: &Path) -> Result<AcquisitionReport>;
}
/// Describes an external, separately licensed acquisition tool. Execution is explicit;
/// OpenRecover never roots, unlocks, flashes, or changes device security settings.
pub struct ExternalAdapter {
    pub executable: PathBuf,
    pub name: String,
}
