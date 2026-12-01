//! What the store keeps of a file the user attached to a request (ADR 0058, section 2, lot
//! A-28f): its path, its name, its size and its SHA-256, never its content. The fingerprint says
//! which version of the file went with the request; sherlockd reads the file itself, again with
//! each request, so that Sherlock sees it as it is now.
//!
//! The file is opened without following a link and without waiting (a pipe never holds the
//! service), a regular file only, hashed up to `MAX_HASHED`; beyond, or when it cannot be read,
//! its size or fingerprint is `null`.

use std::fs::OpenOptions;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Bytes of a file hashed at most.
pub const MAX_HASHED: u64 = 64 * 1024 * 1024;

/// `{"path", "name", "size", "sha256"}` of the file at `path`.
pub fn of(path: &str) -> Value {
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    let (size, sha256) = match hash(Path::new(path)) {
        Some((size, sha256)) => (Some(size), sha256),
        None => (None, None),
    };
    json!({ "path": path, "name": name, "size": size, "sha256": sha256 })
}

/// The file's size, and its SHA-256 in hexadecimal when it is `MAX_HASHED` at most.
fn hash(path: &Path) -> Option<(u64, Option<String>)> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() {
        return None;
    }
    let size = metadata.len();
    if size > MAX_HASHED {
        return Some((size, None));
    }
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    let mut read = 0u64;
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                read += n as u64;
                // Grown past the bound while it was read: no fingerprint.
                if read > MAX_HASHED {
                    return Some((size, None));
                }
                hasher.update(&buffer[..n]);
            }
            Err(_) => return Some((size, None)),
        }
    }
    let digest = hasher.finalize();
    let hex = digest.iter().map(|b| format!("{b:02x}")).collect();
    Some((read, Some(hex)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_gives_its_size_and_sha256_a_link_or_a_folder_nothing() {
        let dir = std::env::temp_dir().join(format!("conversations-hash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("notes.txt");
        std::fs::write(&file, "abc").unwrap();
        let kept = of(file.to_str().unwrap());
        assert_eq!(kept["name"], "notes.txt");
        assert_eq!(kept["size"], 3);
        assert_eq!(
            kept["sha256"],
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let link = dir.join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        for path in [link, dir.clone(), dir.join("gone")] {
            let kept = of(path.to_str().unwrap());
            assert!(kept["size"].is_null() && kept["sha256"].is_null(), "{kept}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
