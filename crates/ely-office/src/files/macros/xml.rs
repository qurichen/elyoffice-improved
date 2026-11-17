use std::io::{self, BufRead, Read};
use quick_xml::{
    events::Event,
    name::{Namespace, ResolveResult},
    reader::NsReader,
};

const OOO: &[u8] = b"http://openoffice.org/2004/office";

#[derive(Clone, Copy)]
struct Limits {
    event: usize,
    active: usize,
    depth: usize,
}

impl Limits {
    const DEFAULT: Self = Self {
        event: 64 * 1024 * 1024,
        active: 4 * 1024 * 1024,
        depth: 1024,
    };
}

pub(super) fn scan(reader: impl BufRead) -> io::Result<bool> {
    scan_with_limits(reader, Limits::DEFAULT)
}

fn scan_with_limits(reader: impl BufRead, limits: Limits) -> io::Result<bool> {
    let mut reader = NsReader::from_reader(Budget { inner: reader, remaining: 0 });
    let mut buf = Vec::new();
    let mut opened = Vec::new();
    let mut active = 0usize;
    loop {
        reader.get_mut().remaining = limits.event;
        let (bound, event) = reader
            .read_resolved_event_into(&mut buf)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        match &event {
            Event::Start(tag) | Event::Empty(tag) => {
                if opened.len() >= limits.depth {
                    return Err(exceeded("nesting"));
                }
                let size = tag.len();
                let total = active
                    .checked_add(size)
                    .ok_or_else(|| exceeded("active-tag"))?;
                if total > limits.active {
                    return Err(exceeded("active-tag"));
                }
                if matches!(&event, Event::Start(_)) {
                    opened.push(size);
                    active = total;
                }
            }
            Event::End(_) => {
                let size = opened.pop().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "XML end tag without start")
                })?;
                active -= size;
            }
            _ => {}
        }
        match (bound, event) {
            (ResolveResult::Bound(Namespace(OOO)), Event::Start(tag) | Event::Empty(tag))
                if tag.local_name().as_ref() == b"library-embedded" =>
            {
                return Ok(true);
            }
            (_, Event::Eof) => return Ok(false),
            _ => {}
        }
        buf.clear();
    }
}

fn exceeded(part: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("XML macro scan {part} budget exceeded"))
}

struct Budget<R> {
    inner: R,
    remaining: usize,
}

impl<R: BufRead> Read for Budget<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let available = self.fill_buf()?;
        let count = available.len().min(bytes.len());
        bytes[..count].copy_from_slice(&available[..count]);
        self.consume(count);
        Ok(count)
    }
}

impl<R: BufRead> BufRead for Budget<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        let bytes = self.inner.fill_buf()?;
        if !bytes.is_empty() && self.remaining == 0 {
            return Err(exceeded("event"));
        }
        Ok(&bytes[..bytes.len().min(self.remaining)])
    }

    fn consume(&mut self, count: usize) {
        assert!(
            count <= self.remaining,
            "the XML reader stays within its buffer"
        );
        self.remaining -= count;
        self.inner.consume(count);
    }
}

#[cfg(test)]
mod tests;
