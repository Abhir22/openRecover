use openrecover_core::{OpenRecoverError, Result};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoRecAvailability {
    pub available: bool,
    pub executable: Option<PathBuf>,
    pub reason: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhotoRecRun {
    pub executable: PathBuf,
    pub image: PathBuf,
    pub output_directory: PathBuf,
    pub exit_code: Option<i32>,
    pub elapsed_millis: u128,
    pub timed_out: bool,
    pub recovered_files: Vec<PathBuf>,
}

pub fn detect(explicit: Option<&Path>) -> PhotoRecAvailability {
    if let Some(path) = explicit {
        return if path.is_file() {
            PhotoRecAvailability {
                available: true,
                executable: Some(path.to_path_buf()),
                reason: "explicit executable exists".into(),
            }
        } else {
            PhotoRecAvailability {
                available: false,
                executable: None,
                reason: format!("explicit executable does not exist: {}", path.display()),
            }
        };
    }
    let names = if cfg!(windows) {
        vec!["photorec_win.exe", "photorec.exe"]
    } else {
        vec!["photorec"]
    };
    for directory in env::split_paths(&env::var_os("PATH").unwrap_or_default()) {
        for name in &names {
            let candidate = directory.join(name);
            if candidate.is_file() {
                return PhotoRecAvailability {
                    available: true,
                    executable: Some(candidate),
                    reason: "found on PATH".into(),
                };
            }
        }
    }
    PhotoRecAvailability {
        available: false,
        executable: None,
        reason:
            "PhotoRec executable was not found on PATH; the upstream checkout contains source only"
                .into(),
    }
}

/// Runs only against a caller-provided image file and isolates all output in a
/// temporary directory. The source image is never opened for writing.
pub fn run_disposable(
    executable: &Path,
    image: &Path,
    timeout: Duration,
) -> Result<(tempfile::TempDir, PhotoRecRun)> {
    if !executable.is_file() || !image.is_file() {
        return Err(OpenRecoverError::InvalidInput(
            "PhotoRec executable and image must be regular files".into(),
        ));
    }
    let output = tempfile::Builder::new()
        .prefix("openrecover-photorec-")
        .tempdir()?;
    let start = Instant::now();
    let mut child = Command::new(executable)
        .args(["/log", "/d"])
        .arg(output.path())
        .args(["/cmd"])
        .arg(image)
        .arg("partition_none,options,mode_ext2,fileopt,everything,enable,search")
        .current_dir(output.path())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| OpenRecoverError::ExternalTool(format!("cannot execute PhotoRec: {e}")))?;
    let (exit_code, timed_out) = loop {
        if let Some(status) = child.try_wait()? {
            break (status.code(), false);
        }
        if start.elapsed() >= timeout {
            child.kill()?;
            let _ = child.wait();
            break (None, true);
        }
        thread::sleep(Duration::from_millis(50));
    };
    let mut recovered_files = Vec::new();
    visit_files(output.path(), &mut recovered_files)?;
    let run = PhotoRecRun {
        executable: executable.to_path_buf(),
        image: image.to_path_buf(),
        output_directory: output.path().to_path_buf(),
        exit_code,
        elapsed_millis: start.elapsed().as_millis(),
        timed_out,
        recovered_files,
    };
    Ok((output, run))
}
fn visit_files(directory: &Path, output: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            visit_files(&path, output)?
        } else if path.is_file() {
            output.push(path)
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_missing_executable_is_unavailable() {
        let a = detect(Some(Path::new("definitely-missing-photorec.exe")));
        assert!(!a.available);
        assert!(a.executable.is_none());
    }
}
