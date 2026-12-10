use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

fn program_file(path: &Path) -> io::Result<()> {
    let m = fs::symlink_metadata(path)?;
    if !m.file_type().is_file() && !(m.is_symlink() && fs::metadata(path)?.is_file()) {
        return Err(io::Error::other("выберите файл программы"));
    }
    Ok(())
}

pub fn rename_program(path: &Path, name: &str) -> io::Result<PathBuf> {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_uppercase();
    let reserved = matches!(
        stem.as_str(),
        "CON" | "NUL" | "AUX" | "PRN" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix)
            .is_some_and(|tail| tail.chars().count() == 1 && "123456789¹²³".contains(tail))
    });
    if reserved
        || name.is_empty()
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
    {
        return Err(io::Error::other("недопустимое имя файла"));
    }
    program_file(path)?;
    let next = path.with_file_name(name);
    if path == next {
        return Ok(next);
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        // MoveFileW fails if another file already has the requested name.
        #[link(name = "kernel32")]
        extern "system" {
            fn MoveFileW(old: *const u16, new: *const u16) -> i32;
        }
        let wide = |p: &Path| {
            p.as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>()
        };
        let (old, new) = (wide(path), wide(&next));
        if unsafe { MoveFileW(old.as_ptr(), new.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    #[cfg(not(windows))]
    {
        fs::hard_link(path, &next)?;
        if let Err(e) = fs::remove_file(path) {
            let _ = fs::remove_file(&next);
            return Err(e);
        }
    }
    Ok(next)
}

#[cfg(windows)]
pub fn reveal_program(path: &Path) -> io::Result<()> {
    use rusterize::windows::api::{
        core::HSTRING,
        Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems},
    };
    program_file(path)?;
    unsafe {
        let item = ILCreateFromPathW(&HSTRING::from(path.as_os_str()));
        if item.is_null() {
            return Err(io::Error::other("Проводник не нашёл файл"));
        }
        let result = SHOpenFolderAndSelectItems(item, None, 0);
        ILFree(Some(item));
        result.map_err(io::Error::other)
    }
}

#[cfg(windows)]
pub fn recycle_program(path: &Path) -> io::Result<()> {
    use rusterize::windows::api::{
        core::HSTRING,
        Win32::{
            System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
            UI::Shell::*,
        },
    };
    program_file(path)?;
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)
            .map_err(io::Error::other)?;
        op.SetOperationFlags(
            FOFX_RECYCLEONDELETE | FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING,
        )
        .map_err(io::Error::other)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)
            .map_err(io::Error::other)?;
        op.DeleteItem(&item, None).map_err(io::Error::other)?;
        op.PerformOperations().map_err(io::Error::other)?;
        if op
            .GetAnyOperationsAborted()
            .map_err(io::Error::other)?
            .as_bool()
        {
            return Err(io::Error::other("удаление отменено"));
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn reveal_program(_: &Path) -> io::Result<()> {
    Err(io::Error::other("Проводник доступен в Windows"))
}
#[cfg(not(windows))]
pub fn recycle_program(_: &Path) -> io::Result<()> {
    Err(io::Error::other("Корзина доступна в Windows"))
}

pub fn write_program(path: &Path, source: &str) -> io::Result<PathBuf> {
    write_bytes(path, source.as_bytes())
}

pub(crate) fn write_bytes(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let path = std::path::absolute(path)?;
    let target = match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_symlink() => fs::canonicalize(&path)?,
        Ok(_) => path.clone(),
        Err(e) if e.kind() == ErrorKind::NotFound => path.clone(),
        Err(e) => return Err(e),
    };
    let (temp_path, mut file) = loop {
        let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let temp = target.with_file_name(format!(".bitdeck-{}-{id}.tmp", std::process::id()));
        if temp
            .file_name()
            .unwrap()
            .eq_ignore_ascii_case(target.file_name().unwrap_or_default())
        {
            continue;
        }
        match File::create_new(&temp) {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = (|| {
        #[cfg(unix)]
        if let Ok(metadata) = fs::metadata(&target) {
            file.set_permissions(metadata.permissions())?;
        }
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        // The temporary file is on the same volume. Rename also replaces an existing file on Windows.
        fs::rename(&temp_path, &target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result.map(|()| path)
}
