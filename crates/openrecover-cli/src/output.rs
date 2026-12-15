use anyhow::{Context, Result};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Resolve not-yet-created targets through their nearest existing ancestor.
fn planned_path(path: &Path) -> Result<PathBuf> {
    let absolute = std::path::absolute(path)?;
    let mut current = absolute.as_path();
    let mut tail = Vec::new();
    while !current.exists() {
        tail.push(
            current
                .file_name()
                .context("target has no existing ancestor")?
                .to_owned(),
        );
        current = current
            .parent()
            .context("target has no existing ancestor")?;
    }
    let mut resolved = fs::canonicalize(current)?;
    for component in tail.into_iter().rev() {
        resolved.push(component);
    }
    Ok(resolved)
}

pub fn validate_targets(source: &Path, root: &Path, database: &Path) -> Result<()> {
    let source = fs::canonicalize(source).context("open scan source")?;
    let root = planned_path(root)?;
    anyhow::ensure!(
        !source.starts_with(&root) && !root.starts_with(&source),
        "choose an output folder separate from the source (neither inside it nor an ancestor)"
    );
    let database = planned_path(database)?;
    anyhow::ensure!(
        database != source && !(source.is_dir() && database.starts_with(&source)),
        "case database must be outside the scanned source folder"
    );
    Ok(())
}

/// Reserve a new output directory so old cases never point at overwritten files.
pub fn session(root: &Path, source: &Path) -> Result<PathBuf> {
    let source = fs::canonicalize(source).context("open scan source")?;
    let planned = planned_path(root)?;
    anyhow::ensure!(
        !source.starts_with(&planned) && !planned.starts_with(&source),
        "choose an output folder separate from the source"
    );
    fs::create_dir_all(root).context("create output folder")?;
    let root = fs::canonicalize(root)?;
    anyhow::ensure!(
        !source.starts_with(&root),
        "output must not be the source folder or an ancestor of it"
    );
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    for sequence in 0..1000 {
        let candidate = root.join(format!("scan-{stamp}-{}-{sequence}", std::process::id()));
        match fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("could not reserve a unique scan folder")
}

/// Map foreign/absolute paths into a portable relative tree. Preserve the exact
/// source path in the manifest; never interpret untrusted metadata as a target.
pub fn relative_tree(original: &str) -> PathBuf {
    let normalized = original.replace('\\', "/");
    let mut out = PathBuf::new();
    if normalized.starts_with("//") {
        out.push("UNC");
    }
    for (index, component) in normalized.split('/').filter(|c| !c.is_empty()).enumerate() {
        if index == 0
            && component.len() == 2
            && component.as_bytes()[0].is_ascii_alphabetic()
            && component.ends_with(':')
        {
            out.push(&component[..1]);
        } else {
            out.push(safe_component(component));
        }
    }
    if out.as_os_str().is_empty() {
        out.push("unnamed");
    }
    out
}

fn safe_component(value: &str) -> String {
    let mut out = String::new();
    let trailing = value.trim_end_matches(['.', ' ']).len();
    for (index, c) in value.char_indices() {
        if c.is_control()
            || matches!(
                c,
                '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '%'
            )
            || index >= trailing
        {
            for byte in c.to_string().bytes() {
                out.push_str(&format!("%{byte:02X}"));
            }
        } else {
            out.push(c);
        }
    }
    let stem = value.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'))
    {
        out.insert_str(0, "%5F");
    }
    if out.len() > 120 {
        let digest = media_validation::sha256(value.as_bytes());
        let mut end = 80;
        while !out.is_char_boundary(end) {
            end -= 1;
        }
        out.truncate(end);
        out.push_str(&format!("~{}", &digest[..16]));
    }
    out
}

pub fn write_unique(desired: &Path, bytes: &[u8]) -> Result<PathBuf> {
    let parent = desired.parent().context("output file has no parent")?;
    let parent = ensure_directory(parent)?;
    let stem = desired.file_stem().unwrap_or_default().to_string_lossy();
    let extension = desired
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    for sequence in 0..100_000 {
        let path = if sequence == 0 {
            parent.join(desired.file_name().context("output file has no name")?)
        } else {
            parent.join(format!("{stem}~{sequence}{extension}"))
        };
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                file.write_all(bytes)
                    .with_context(|| format!("write {}", path.display()))?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists || path.is_dir() => continue,
            Err(e) => return Err(e).with_context(|| format!("create {}", path.display())),
        }
    }
    anyhow::bail!("too many output name collisions")
}

// A deleted path can have been a file in one deletion and a directory in another.
// Disambiguate the exported directory while keeping exact originals in metadata.
fn ensure_directory(desired: &Path) -> Result<PathBuf> {
    if desired.is_dir() {
        return Ok(desired.to_path_buf());
    }
    let parent = desired.parent().context("directory has no parent")?;
    let parent = ensure_directory(parent)?;
    let name = desired
        .file_name()
        .context("directory has no name")?
        .to_string_lossy();
    for sequence in 0..100_000 {
        let path = parent.join(if sequence == 0 {
            name.to_string()
        } else {
            format!("{name}~directory-{sequence}")
        });
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(_) if path.is_dir() => return Ok(path),
            Err(_) if path.is_file() => continue,
            Err(error) => return Err(error.into()),
        }
    }
    anyhow::bail!("too many output directory collisions")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maps_windows_and_traversal_paths_inside_output() {
        assert_eq!(
            relative_tree(r"C:\Photos\Trip\雪.jpg"),
            PathBuf::from("C/Photos/Trip/雪.jpg")
        );
        assert_eq!(
            relative_tree("../../CON/a:b.jpg"),
            PathBuf::from("%2E%2E/%2E%2E/%5FCON/a%3Ab.jpg")
        );
        assert!(relative_tree(r"\\server\share\pic.jpg").starts_with("UNC/server/share"));
    }
    #[test]
    fn preserves_existing_files_on_name_collision() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("a.jpg");
        let first = write_unique(&path, b"first").unwrap();
        let second = write_unique(&path, b"second").unwrap();
        assert_ne!(first, second);
        assert_eq!(fs::read(first).unwrap(), b"first");
        assert_eq!(fs::read(second).unwrap(), b"second");
    }
    #[test]
    fn reserves_distinct_sessions_and_rejects_source_output() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir(&source).unwrap();
        assert!(session(&source, &source).is_err());
        assert!(session(&source.join("nested"), &source).is_err());
        assert!(!source.join("nested").exists());
        let root = temp.path().join("output");
        assert_ne!(
            session(&root, &source).unwrap(),
            session(&root, &source).unwrap()
        );
    }
    #[test]
    fn preflight_rejects_database_inside_source_before_creating_output() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir(&source).unwrap();
        let output = temp.path().join("output");
        assert!(validate_targets(&source, &output, &source.join("case.db")).is_err());
        assert!(!output.exists());
    }
    #[test]
    fn disambiguates_reused_file_and_directory_names() {
        let temp = tempfile::tempdir().unwrap();
        let file = write_unique(&temp.path().join("a.jpg"), b"file").unwrap();
        let child = write_unique(&temp.path().join("a.jpg/child.png"), b"child").unwrap();
        assert_eq!(fs::read(file).unwrap(), b"file");
        assert_eq!(fs::read(child).unwrap(), b"child");
        fs::create_dir(temp.path().join("folder.jpg")).unwrap();
        let collision = write_unique(&temp.path().join("folder.jpg"), b"another").unwrap();
        assert_eq!(fs::read(collision).unwrap(), b"another");
    }
}
