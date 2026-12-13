//! Sandbox filesystem: satu akar, jalur relatif, teks saja.
//!
//! Batas yang ditegakkan di sini:
//! - jalur absolut, `..`, dan prefiks Windows ditolak;
//! - `.jeumpa/` dicadangkan untuk audit log dan pending, jadi rencana tidak
//!   bisa menulis atau menghapusnya;
//! - symlink yang menunjuk keluar akar ditolak, termasuk symlink menggantung;
//! - berkas dibatasi ukurannya dan harus UTF-8.
//!
//! Batas jaringan tidak ada di kode ini, karena kode ini tidak punya
//! jaringan sama sekali; buktinya di `tests/no_network.rs` dan dijalankan
//! tanpa antarmuka jaringan oleh `scripts/agent-sandbox.sh`.

use crate::AgentError;
use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

/// Direktori milik agen di dalam akar sandbox.
pub const META_DIR: &str = ".jeumpa";

/// Batas kerja satu agen.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Ukuran maksimum satu berkas teks, dalam byte.
    pub max_file_bytes: usize,
    /// Jumlah operasi maksimum dalam satu rencana.
    pub max_ops: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_file_bytes: 256 * 1024,
            max_ops: 32,
        }
    }
}

/// Satu akar direktori dengan jalur yang sudah diperiksa.
pub struct Sandbox {
    root: PathBuf,
    limits: Limits,
}

impl Sandbox {
    /// Membuka akar sandbox. Akar harus ada dan berupa direktori.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, AgentError> {
        let root = root.as_ref();
        let root = root.canonicalize().map_err(|error| {
            AgentError::Sandbox(format!(
                "akar sandbox `{}` tidak bisa dipakai: {error}",
                root.display()
            ))
        })?;
        if !root.is_dir() {
            return Err(AgentError::Sandbox(format!(
                "akar sandbox `{}` bukan direktori",
                root.display()
            )));
        }
        Ok(Self {
            root,
            limits: Limits::default(),
        })
    }

    /// Mengganti batas kerja.
    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Akar yang sudah dikanonikalisasi.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Batas kerja yang berlaku.
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Direktori audit dan pending di dalam akar.
    pub fn metadata_dir(&self) -> PathBuf {
        self.root.join(META_DIR)
    }

    /// Memeriksa satu jalur relatif dan mengembalikan jalur absolutnya.
    pub fn resolve(&self, relative: &str) -> Result<PathBuf, AgentError> {
        if relative.is_empty() {
            return Err(AgentError::Sandbox(String::from("jalur kosong")));
        }
        if relative.contains('\0') {
            return Err(AgentError::Sandbox(format!(
                "jalur `{relative}` memuat byte NUL"
            )));
        }
        let path = Path::new(relative);
        if path.is_absolute() {
            return Err(AgentError::Sandbox(format!(
                "`{relative}` absolut; agen hanya menulis jalur relatif di dalam sandbox"
            )));
        }
        for component in path.components() {
            match component {
                Component::Normal(name) if name == OsStr::new(META_DIR) => {
                    return Err(AgentError::Sandbox(format!(
                        "`{relative}` ada di dalam `{META_DIR}`, direktori audit yang dicadangkan"
                    )));
                }
                Component::Normal(_) | Component::CurDir => {}
                _ => {
                    return Err(AgentError::Sandbox(format!(
                        "`{relative}` keluar dari sandbox"
                    )));
                }
            }
        }

        let joined = self.root.join(path);
        let existing = nearest_existing(&joined);
        let real = existing.canonicalize().map_err(|error| {
            AgentError::Sandbox(format!(
                "`{}` tidak bisa diselesaikan: {error}",
                existing.display()
            ))
        })?;
        if !real.starts_with(&self.root) {
            return Err(AgentError::Sandbox(format!(
                "`{relative}` menunjuk keluar sandbox"
            )));
        }

        // Symlink menggantung: `exists()` salah, jadi periksa metadata tautan.
        if let Ok(metadata) = std::fs::symlink_metadata(&joined) {
            if metadata.file_type().is_symlink() {
                let target = joined.canonicalize().map_err(|error| {
                    AgentError::Sandbox(format!(
                        "`{relative}` adalah symlink yang tidak bisa diselesaikan: {error}"
                    ))
                })?;
                if !target.starts_with(&self.root) {
                    return Err(AgentError::Sandbox(format!(
                        "`{relative}` adalah symlink keluar sandbox"
                    )));
                }
            }
        }
        Ok(joined)
    }

    /// Membaca berkas teks; `None` bila belum ada.
    pub fn read(&self, relative: &str) -> Result<Option<String>, AgentError> {
        let path = self.resolve(relative)?;
        match std::fs::read(&path) {
            Ok(bytes) => {
                if bytes.len() > self.limits.max_file_bytes {
                    return Err(AgentError::Sandbox(format!(
                        "`{relative}` berukuran {} byte, melewati batas {} byte",
                        bytes.len(),
                        self.limits.max_file_bytes
                    )));
                }
                match String::from_utf8(bytes) {
                    Ok(text) => Ok(Some(text)),
                    Err(_) => Err(AgentError::Sandbox(format!(
                        "`{relative}` bukan teks UTF-8; lapisan diff hanya menangani teks"
                    ))),
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(AgentError::Io(format!(
                "`{}` tidak bisa dibaca: {error}",
                path.display()
            ))),
        }
    }

    /// Menulis berkas teks di dalam sandbox.
    pub fn write(&self, relative: &str, text: &str) -> Result<(), AgentError> {
        if text.len() > self.limits.max_file_bytes {
            return Err(AgentError::Sandbox(format!(
                "`{relative}` akan berukuran {} byte, melewati batas {} byte",
                text.len(),
                self.limits.max_file_bytes
            )));
        }
        let path = self.resolve(relative)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                AgentError::Io(format!("`{}` tidak bisa dibuat: {error}", parent.display()))
            })?;
        }
        // Periksa ulang setelah direktori dibuat, supaya symlink baru tidak
        // membawa tulisan keluar sandbox.
        let path = self.resolve(relative)?;
        std::fs::write(&path, text).map_err(|error| {
            AgentError::Io(format!("`{}` tidak bisa ditulis: {error}", path.display()))
        })
    }

    /// Menghapus berkas; `false` bila memang tidak ada.
    pub fn remove(&self, relative: &str) -> Result<bool, AgentError> {
        let path = self.resolve(relative)?;
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(AgentError::Io(format!(
                "`{}` tidak bisa dihapus: {error}",
                path.display()
            ))),
        }
    }
}

fn nearest_existing(path: &Path) -> PathBuf {
    let mut current = path.to_path_buf();
    loop {
        if current.exists() {
            return current;
        }
        match current.parent() {
            Some(parent) => current = parent.to_path_buf(),
            None => return current,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Sandbox;

    fn scratch(name: &str) -> std::path::PathBuf {
        let path =
            std::env::temp_dir().join(format!("jeumpa-sandbox-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn rejects_paths_outside_the_root() {
        let scratch = scratch("paths");
        let root = scratch.join("root");
        std::fs::create_dir_all(&root).unwrap();
        let sandbox = Sandbox::open(&root).unwrap();
        assert!(sandbox.resolve("../outside.txt").is_err());
        assert!(sandbox.resolve("/etc/passwd").is_err());
        assert!(sandbox.resolve(".jeumpa/audit.jsonl").is_err());
        assert!(sandbox.resolve(".jeumpa").is_err());
        assert!(sandbox.resolve("docs/notes.md").is_ok());
        std::fs::remove_dir_all(&scratch).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn refuses_to_write_through_an_outside_symlink() {
        let scratch = scratch("symlink");
        let root = scratch.join("root");
        std::fs::create_dir_all(&root).unwrap();
        let outside = scratch.join("outside.txt");
        std::fs::write(&outside, "keep\n").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link.txt")).unwrap();

        let sandbox = Sandbox::open(&root).unwrap();
        assert!(sandbox.resolve("link.txt").is_err());
        assert!(sandbox.write("link.txt", "changed\n").is_err());
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep\n");
        std::fs::remove_dir_all(&scratch).unwrap();
    }

    #[test]
    fn read_and_write_stay_inside() {
        let scratch = scratch("rw");
        let root = scratch.join("root");
        std::fs::create_dir_all(&root).unwrap();
        let sandbox = Sandbox::open(&root).unwrap();
        assert_eq!(sandbox.read("docs/a.md").unwrap(), None);
        sandbox.write("docs/a.md", "hello\n").unwrap();
        assert_eq!(
            sandbox.read("docs/a.md").unwrap().as_deref(),
            Some("hello\n")
        );
        assert!(sandbox.remove("docs/a.md").unwrap());
        assert!(!sandbox.remove("docs/a.md").unwrap());
        std::fs::remove_dir_all(&scratch).unwrap();
    }

    #[test]
    fn enforces_the_file_size_limit() {
        let scratch = scratch("size");
        let root = scratch.join("root");
        std::fs::create_dir_all(&root).unwrap();
        let sandbox = Sandbox::open(&root).unwrap().with_limits(super::Limits {
            max_file_bytes: 4,
            max_ops: 1,
        });
        assert!(sandbox.write("big.txt", "12345").is_err());
        assert!(sandbox.write("ok.txt", "1234").is_ok());
        std::fs::remove_dir_all(&scratch).unwrap();
    }
}
