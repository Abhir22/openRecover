use openrecover_core::{RecoveredFile, Result};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ForensicReport {
    pub tool_version: String,
    pub generated_utc: String,
    pub source: Option<String>,
    pub results: Vec<RecoveredFile>,
    pub limitations: Vec<String>,
}
pub fn write_json(report: &ForensicReport, path: &Path) -> Result<()> {
    let data = serde_json::to_vec_pretty(report)
        .map_err(|e| openrecover_core::OpenRecoverError::InvalidInput(e.to_string()))?;
    fs::write(path, data)?;
    Ok(())
}
