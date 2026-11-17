use super::{FINDINGS, Finding, Kind, Report, error};

pub(super) fn kind(ch: char) -> Option<Kind> {
    match ch as u32 {
        0x061C | 0x200E..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 => Some(Kind::Bidi),
        0x00A0 | 0x1680 | 0x2000..=0x200A | 0x202F | 0x205F | 0x3000 => Some(Kind::Space),
        0x00AD
        | 0x034F
        | 0x115F..=0x1160
        | 0x17B4..=0x17B5
        | 0x180B..=0x180F
        | 0x200B..=0x200D
        | 0x2060..=0x2064
        | 0x206A..=0x206F
        | 0x3164
        | 0xFE00..=0xFE0F
        | 0xFEFF
        | 0xFFA0
        | 0xFFF9..=0xFFFB
        | 0x1BCA0..=0x1BCA3
        | 0x1D173..=0x1D17A
        | 0xE0000..=0xE007F
        | 0xE0100..=0xE01EF => Some(Kind::Hidden),
        _ if ch.is_control() && !matches!(ch, '\t' | '\r' | '\n') => Some(Kind::Hidden),
        _ => None,
    }
}

pub(super) fn scan(report: &mut Report, source: &str, node: usize) -> std::io::Result<()> {
    let (mut line, mut column, mut cr) = (1, 1, false);
    for (byte, ch) in source.char_indices() {
        if report.format == "txt" && byte == 0 && ch == '\u{FEFF}' && node == 0 {
            continue;
        }
        report.total += 1;
        if let Some(kind) = kind(ch) {
            if report.findings.len() == FINDINGS {
                return Err(error("marks.limit"));
            }
            report.findings.push(Finding {
                kind,
                code: ch,
                byte,
                line,
                column,
                node,
                context: source[byte..].chars().take(16).collect(),
                location: None,
                editable: report.blocked.is_none()
                    && (kind == Kind::Space || matches!(ch, '\u{200B}' | '\u{FEFF}')),
            });
        }
        if ch == '\r' || (ch == '\n' && !cr) {
            line += 1;
            column = 1;
        } else if ch != '\n' {
            column += 1;
        }
        cr = ch == '\r';
    }
    Ok(())
}
