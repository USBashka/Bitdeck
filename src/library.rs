use crate::files;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_RECORD: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub(crate) struct Library {
    directory: Option<PathBuf>,
    paths: Vec<PathBuf>,
    unsaved: Vec<PathBuf>,
}

impl Library {
    #[cfg(test)]
    pub fn system() -> (Self, Option<io::Error>) {
        // Unit tests opt into persistent storage by supplying their own directory.
        (Self::default(), None)
    }

    #[cfg(not(test))]
    pub fn system() -> (Self, Option<io::Error>) {
        let directory = std::env::var_os("BITDECK_LIBRARY_DIR")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("LOCALAPPDATA")
                    .or_else(|| std::env::var_os("XDG_DATA_HOME"))
                    .map(PathBuf::from)
                    .or_else(|| {
                        std::env::var_os("HOME")
                            .map(|home| PathBuf::from(home).join(".local/share"))
                    })
                    .map(|data| data.join("Bitdeck").join("library"))
            });
        match directory {
            Some(directory) => Self::load(directory),
            None => (
                Self::default(),
                Some(io::Error::other("не найдена папка данных пользователя")),
            ),
        }
    }

    pub fn load(directory: PathBuf) -> (Self, Option<io::Error>) {
        let mut library = Self {
            directory: Some(directory.clone()),
            ..Self::default()
        };
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return (library, None),
            Err(error) => return (library, Some(error)),
        };
        let mut records = Vec::new();
        let mut issue = None;
        for entry in entries {
            match entry {
                Ok(entry) if entry.path().extension().is_some_and(|ext| ext == "path") => {
                    records.push(entry.path());
                }
                Ok(_) => {}
                Err(error) => {
                    issue.get_or_insert(error);
                }
            }
        }
        records.sort_unstable_by(|a, b| b.cmp(a));
        for record in records {
            match fs::read(record).and_then(decode_path) {
                Ok(path) if path.is_absolute() => {
                    if !library.contains(&path) {
                        library.paths.push(path);
                    }
                }
                Ok(_) => {
                    issue.get_or_insert_with(invalid_record);
                }
                Err(error) => {
                    issue.get_or_insert(error);
                }
            }
        }
        (library, issue)
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }

    pub fn forget(&mut self, path: &Path) -> io::Result<()> {
        self.paths.retain(|p| !same_path(p, path));
        self.unsaved.retain(|p| !same_path(p, path));
        let Some(dir) = &self.directory else {
            return Ok(());
        };
        let entries = match fs::read_dir(dir) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            other => other?,
        };
        for entry in entries {
            let record = entry?.path();
            if record.extension().is_none_or(|ext| ext != "path") {
                continue;
            }
            match fs::read(&record).and_then(decode_path) {
                Ok(old) if same_path(&old, path) => {
                    if let Err(e) = fs::remove_file(record) {
                        if e.kind() != io::ErrorKind::NotFound {
                            return Err(e);
                        }
                    }
                }
                Err(e)
                    if e.kind() != io::ErrorKind::NotFound
                        && e.kind() != io::ErrorKind::InvalidData =>
                {
                    return Err(e)
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn contains(&self, path: &Path) -> bool {
        self.paths.iter().any(|entry| same_path(entry, path))
    }

    pub fn remember(&mut self, path: &Path) -> io::Result<()> {
        if !self.contains(path) {
            self.paths.insert(0, path.to_owned());
            self.unsaved.push(path.to_owned());
        }
        if self.unsaved.is_empty() {
            return Ok(());
        }
        let Some(directory) = &self.directory else {
            #[cfg(test)]
            {
                self.unsaved.clear();
                return Ok(());
            }
            #[cfg(not(test))]
            return Err(io::Error::other("не найдена папка данных пользователя"));
        };
        fs::create_dir_all(directory)?;
        // Each addition has its own record. Two running instances can never replace each other's lists.
        while let Some(path) = self.unsaved.first() {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos();
            let id = NEXT_RECORD.fetch_add(1, Ordering::Relaxed);
            let record = directory.join(format!(
                "{stamp:032}-{:010}-{id:020}.path",
                std::process::id()
            ));
            files::write_bytes(&record, &encode_path(path)?)?;
            self.unsaved.remove(0);
        }
        Ok(())
    }
}

fn invalid_record() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "повреждена запись библиотеки")
}

#[cfg(windows)]
fn encode_path(path: &Path) -> io::Result<Vec<u8>> {
    use std::os::windows::ffi::OsStrExt;
    Ok(path
        .as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect())
}

#[cfg(windows)]
fn decode_path(bytes: Vec<u8>) -> io::Result<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    if bytes.len() % 2 != 0 {
        return Err(invalid_record());
    }
    let wide: Vec<_> = bytes
        .chunks_exact(2)
        .map(|p| u16::from_le_bytes([p[0], p[1]]))
        .collect();
    if wide.contains(&0) {
        return Err(invalid_record());
    }
    Ok(PathBuf::from(OsString::from_wide(&wide)))
}

#[cfg(unix)]
fn encode_path(path: &Path) -> io::Result<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt;
    Ok(path.as_os_str().as_bytes().to_owned())
}

#[cfg(unix)]
fn decode_path(bytes: Vec<u8>) -> io::Result<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    if bytes.contains(&0) {
        return Err(invalid_record());
    }
    Ok(std::ffi::OsString::from_vec(bytes).into())
}

#[cfg(not(any(windows, unix)))]
fn encode_path(path: &Path) -> io::Result<Vec<u8>> {
    Ok(path
        .to_str()
        .ok_or_else(invalid_record)?
        .as_bytes()
        .to_vec())
}

#[cfg(not(any(windows, unix)))]
fn decode_path(bytes: Vec<u8>) -> io::Result<PathBuf> {
    Ok(String::from_utf8(bytes)
        .map_err(|_| invalid_record())?
        .into())
}

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn CompareStringOrdinal(
                a: *const u16,
                len_a: i32,
                b: *const u16,
                len_b: i32,
                ignore_case: i32,
            ) -> i32;
        }
        let a: Vec<_> = a.as_os_str().encode_wide().collect();
        let b: Vec<_> = b.as_os_str().encode_wide().collect();
        // The API reads exactly these two UTF-16 slices and returns CSTR_EQUAL (2) on equality.
        unsafe {
            CompareStringOrdinal(a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32, 1) == 2
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}
