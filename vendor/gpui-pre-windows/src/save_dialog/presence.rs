use std::{io, path::Path};

pub(crate) fn target_exists(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::target_exists;

    #[test]
    fn selection_distinguishes_existing_and_missing_targets() {
        let existing = std::env::current_exe().expect("test executable");
        let missing = existing.with_file_name(format!("missing-save-{}.docx", std::process::id()));
        assert!(target_exists(&existing).expect("existing target"));
        assert!(!target_exists(&missing).expect("missing target"));
    }

    #[test]
    fn an_unreadable_target_is_not_reported_as_missing() {
        let error = target_exists(std::path::Path::new("invalid\0target")).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
    }
}
