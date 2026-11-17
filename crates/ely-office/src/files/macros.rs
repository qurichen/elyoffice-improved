use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};

mod xml;

pub(super) fn scan(reader: &mut (impl Read + Seek)) -> io::Result<bool> {
    let mut head = [0; 8];
    let count = prefix(reader, &mut head)?;
    let head = &head[..count];
    if head.starts_with(b"PK\x03\x04") {
        return zip(reader);
    }
    if head == [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1] {
        reader.seek(SeekFrom::Start(512))?;
        return ole(&mut BufReader::new(reader));
    }
    let head = head.strip_prefix(b"\xef\xbb\xbf").unwrap_or(head);
    if head
        .trim_ascii_start()
        .first()
        .is_some_and(|first| *first != b'<')
    {
        return Ok(false);
    }
    reader.rewind()?;
    let mut reader = BufReader::new(reader);
    let mut bom = [0; 3];
    let count = prefix(&mut reader, &mut bom)?;
    if count != 3 || bom != [0xef, 0xbb, 0xbf] {
        reader.rewind()?;
    }
    loop {
        let bytes = reader.fill_buf()?;
        let spaces = bytes.len() - bytes.trim_ascii_start().len();
        if spaces < bytes.len() {
            if bytes[spaces] != b'<' {
                return Ok(false);
            }
            reader.consume(spaces);
            break;
        }
        if bytes.is_empty() {
            return Ok(false);
        }
        reader.consume(spaces);
    }
    flat(reader)
}

fn prefix(reader: &mut impl Read, bytes: &mut [u8]) -> io::Result<usize> {
    let mut count = 0;
    while count < bytes.len() {
        match reader.read(&mut bytes[count..]) {
            Ok(0) => break,
            Ok(read) => count += read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(count)
}

fn flat(reader: impl BufRead) -> io::Result<bool> {
    xml::scan(reader)
}

fn zip(reader: &mut (impl Read + Seek)) -> io::Result<bool> {
    let bad = || io::Error::new(io::ErrorKind::InvalidData, "a damaged zip directory");
    let unsupported = || {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "ZIP64 or split macro scan is unsupported",
        )
    };
    let length = reader.seek(SeekFrom::End(0))?;
    if length < 22 {
        return Err(bad());
    }
    let tail_len = length.min(22 + u16::MAX as u64) as usize;
    reader.seek(SeekFrom::End(-(tail_len as i64)))?;
    let mut tail = vec![0; tail_len];
    reader.read_exact(&mut tail)?;
    let mut chosen = None;
    for at in (0..=tail.len() - 22).rev() {
        if !tail[at..].starts_with(b"PK\x05\x06")
            || at + 22 + word(&tail[at + 20..]) as usize != tail.len()
        {
            continue;
        }
        let end = &tail[at..at + 22];
        if word(&end[10..]) == 0 {
            continue;
        }
        let after_directory = dword(&end[16..]) as u64 + dword(&end[12..]) as u64;
        let position = length - tail_len as u64 + at as u64;
        if directory_gap(reader, after_directory, position)? {
            chosen = Some(at);
            break;
        }
    }
    let at = chosen.ok_or_else(bad)?;
    let end = &tail[at..at + 22];
    let count = word(&end[10..]);
    let size = dword(&end[12..]);
    let offset = dword(&end[16..]);
    if word(&end[4..]) != 0
        || word(&end[6..]) != 0
        || word(&end[8..]) != count
        || count == u16::MAX
        || size == u32::MAX
        || offset == u32::MAX
    {
        return Err(unsupported());
    }
    let directory_end = offset as u64 + size as u64;
    if directory_end > length - tail_len as u64 + at as u64 {
        return Err(bad());
    }
    reader.seek(SeekFrom::Start(offset as u64))?;
    let mut found = false;
    for _ in 0..count {
        let start = reader.stream_position()?;
        if start + 46 > directory_end {
            return Err(bad());
        }
        let mut header = [0; 46];
        reader.read_exact(&mut header)?;
        if !header.starts_with(b"PK\x01\x02") {
            return Err(bad());
        }
        if word(&header[34..]) != 0 {
            return Err(unsupported());
        }
        let name_len = word(&header[28..]) as usize;
        let skip = word(&header[30..]) as u64 + word(&header[32..]) as u64;
        let next = start + 46 + name_len as u64 + skip;
        if next > directory_end {
            return Err(bad());
        }
        let mut name = vec![0; name_len];
        reader.read_exact(&mut name)?;
        found |= name.ends_with(b"vbaProject.bin") || name.starts_with(b"Basic/");
        reader.seek(SeekFrom::Start(next))?;
    }
    let position = reader.stream_position()?;
    if !directory_gap(reader, position, directory_end)? {
        return Err(bad());
    }
    Ok(found)
}

fn word(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn directory_gap(reader: &mut (impl Read + Seek), start: u64, end: u64) -> io::Result<bool> {
    if start == end {
        return Ok(true);
    }
    let Some(length) = end.checked_sub(start) else {
        return Ok(false);
    };
    if !(6..=6 + u16::MAX as u64).contains(&length) {
        return Ok(false);
    }
    reader.seek(SeekFrom::Start(start))?;
    let mut signature = [0; 6];
    reader.read_exact(&mut signature)?;
    Ok(signature.starts_with(b"PK\x05\x05") && 6 + word(&signature[4..]) as u64 == length)
}

fn dword(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn ole(reader: &mut impl Read) -> io::Result<bool> {
    let name: Vec<_> = "_VBA_PROJECT"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let mut entry = [0; 128];
    while prefix(reader, &mut entry)? == entry.len() {
        if entry.starts_with(&name)
            && word(&entry[64..]) as usize == name.len() + 2
            && entry[66] == 2
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
pub(super) fn ole_has_vba(bytes: &[u8]) -> bool {
    scan(&mut io::Cursor::new(bytes)).expect("a byte slice reads")
}

#[cfg(test)]
mod tests;
