use std::io;

use crate::{
    ffi::Document,
    ipc::{self, Unpack},
};

pub(in crate::worker) fn reset_selection(unpack: &mut Unpack) -> io::Result<Vec<u8>> {
    super::with_doc(unpack.u64()?, |doc| {
        doc.reset_selection();
        if doc.selection_type() != 0 {
            return Err(io::Error::other("the kernel kept its selection"));
        }
        Ok(Vec::new())
    })?
}

pub(super) fn check_scope(doc: &Document, command: &str, values: &[&str]) -> io::Result<()> {
    if command != "find.replace_selection" {
        return Ok(());
    }
    if values[0].is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "find text is empty"));
    }
    if doc.kind() != 0 || doc.selection_text()?.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "select text in a Writer document before replacing within the selection",
        ));
    }
    Ok(())
}

pub(super) fn no_matches() -> io::Error {
    io::Error::other(format!("{}no matches in the selected text", ipc::NOTHING))
}
