//! One hash of the sources of a module: it changes when a rebuild of the module can give another sound.

use std::{fs, path::Path};

use sha2::{Digest, Sha256};

/// Every file of the module but its build output, its tests and hidden files, in name order.
pub(crate) fn module_digest(dir: &Path) -> Result<String, String> {
    fn walk(root: &Path, dir: &Path, hash: &mut Sha256) -> std::io::Result<()> {
        let mut paths = fs::read_dir(dir)?
            .map(|entry| Ok(entry?.path()))
            .collect::<std::io::Result<Vec<_>>>()?;
        paths.sort();
        for path in paths {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name.starts_with('.') || (dir == root && (name == "build" || name == "tests")) {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, hash)?;
            } else {
                let relative = path.strip_prefix(root).unwrap_or(&path);
                hash.update(relative.to_string_lossy().as_bytes());
                let bytes = fs::read(&path)?;
                hash.update((bytes.len() as u64).to_le_bytes());
                hash.update(bytes);
            }
        }
        Ok(())
    }
    let mut hash = Sha256::new();
    walk(dir, dir, &mut hash).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(format!("{:x}", hash.finalize()))
}
