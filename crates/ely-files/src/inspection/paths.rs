use std::{fs::{File, OpenOptions}, io, path::{Component, Path, PathBuf}};

pub(super) struct Guard {
    pub path: PathBuf,
    _parents: Vec<File>,
}

fn opened(path: &Path, directory: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE};
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | if directory { FILE_FLAG_BACKUP_SEMANTICS } else { 0 })
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    }
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        if metadata.file_attributes() & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(super::error("marks.link"));
        }
    }
    #[cfg(not(windows))]
    if path.symlink_metadata()?.file_type().is_symlink() {
        return Err(super::error("marks.link"));
    }
    if metadata.is_dir() != directory || (!directory && !metadata.is_file()) {
        return Err(super::error("marks.unsupported"));
    }
    Ok(file)
}

impl Guard {
    pub fn target(path: &Path) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        if path.components().any(|part| matches!(part, Component::ParentDir)) || path.file_name().is_none() {
            return Err(super::error("marks.link"));
        }
        let mut parents = Vec::new();
        let mut chain: Vec<_> = path.parent().ok_or_else(|| super::error("marks.link"))?.ancestors().collect();
        chain.reverse();
        for parent in chain {
            parents.push(opened(parent, true)?);
        }
        match path.symlink_metadata() {
            Ok(metadata) => {
                if metadata.file_type().is_symlink() { return Err(super::error("marks.link")); }
                #[cfg(windows)]
                {
                    use std::os::windows::fs::MetadataExt as _;
                    if metadata.file_attributes() & windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                        return Err(super::error("marks.link"));
                    }
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        Ok(Self { path, _parents: parents })
    }
    pub fn source(path: &Path) -> io::Result<(Self, File)> {
        let guard = Self::target(path)?;
        let file = opened(&guard.path, false)?;
        Ok((guard, file))
    }
}
