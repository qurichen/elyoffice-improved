//! Explicit changes only.
use super::{Kind, Report, error};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    io::{self, Read, Seek, Write},
    path::Path,
};

impl Report {
    pub fn preview(&self, selected: &[usize]) -> io::Result<Vec<u8>> {
        if self.binary.is_some() {
            return self.binary_preview(selected, &AtomicBool::new(false));
        }
        if selected.is_empty() {
            return Ok(self.original.as_bytes().to_vec());
        }
        if let Some(reason) = self.blocked {
            return Err(error(reason));
        }
        if self.format != "txt" {
            return Err(error("marks.unsupported"));
        }
        let mut changes = Vec::new();
        for index in selected {
            let hit = self
                .findings
                .get(*index)
                .ok_or_else(|| error("marks.invalid_selection"))?;
            let allowed = super::classify::kind(hit.code) == Some(Kind::Space)
                || hit.code == '\u{200B}'
                || hit.code == '\u{FEFF}' && hit.byte != 0;
            if !allowed
                || !hit.editable
                || self.original.get(hit.byte..).and_then(|s| s.chars().next()) != Some(hit.code)
            {
                return Err(error("marks.invalid_selection"));
            }
            changes.push(hit);
        }
        changes.sort_by_key(|hit| hit.byte);
        let mut result = Vec::new();
        let mut from = 0;
        for hit in changes {
            if hit.byte < from {
                return Err(error("marks.invalid_selection"));
            }
            result.extend_from_slice(&self.original.as_bytes()[from..hit.byte]);
            if hit.kind == Kind::Space {
                result.push(b' ');
            }
            from = hit.byte + hit.code.len_utf8();
        }
        result.extend_from_slice(&self.original.as_bytes()[from..]);
        Ok(result)
    }
    pub fn export_copy(&self, target: &Path, selected: &[usize]) -> io::Result<()> {
        self.export_copy_cancellable(target, selected, &AtomicBool::new(false))
    }
    pub fn export_copy_cancellable(
        &self,
        target: &Path,
        selected: &[usize],
        cancelled: &AtomicBool,
    ) -> io::Result<()> {
        if self.binary.is_some() {
            return self.binary_export(target, selected, cancelled);
        }
        let check = || {
            if cancelled.load(Ordering::Acquire) {
                Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "marks.cancelled",
                ))
            } else {
                Ok(())
            }
        };
        check()?;
        if selected.is_empty() {
            return Err(error("marks.empty"));
        }
        let source = self
            .path
            .as_ref()
            .ok_or_else(|| error("marks.selection_only"))?;
        let (_source_guard, _file) = super::paths::Guard::source(source)?;
        let _target_guard = super::paths::Guard::target(target)?;
        let current = super::inspect(source)?;
        if let Some(reason) = current.blocked {
            return Err(error(reason));
        }
        if current.original != self.original {
            return Err(error("marks.changed"));
        }
        if !target
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
        {
            return Err(error("marks.unsupported"));
        }
        if crate::same_file(source, target)? {
            return Err(error("marks.original"));
        }
        let bytes = self.preview(selected)?;
        crate::recovery::publish_copy(target, |file| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            file.rewind()?;
            let mut checked = Vec::new();
            file.read_to_end(&mut checked)?;
            if checked != bytes {
                return Err(error("marks.verify"));
            }
            if super::file::read(source)? != self.original {
                return Err(error("marks.changed"));
            }
            check()?;
            Ok(())
        })?;
        if super::file::read(target)?.as_bytes() != bytes {
            return Err(error("marks.verify"));
        }
        Ok(())
    }
}
