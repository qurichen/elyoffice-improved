pub(super) const LIMIT: usize = 64 * 1024;
pub(super) const PREVIEW: usize = 8192;
pub(super) const MARKER: &str = "[[ElyOffice AI translation]]";
pub(super) const GENERATED_MARKER: &str = "[[ElyOffice AI generated text]]";

#[derive(Debug)]
pub(super) struct Scan {
    pub preview: String,
    pub count: usize,
    pub positions: Vec<(usize, u32)>,
    pub truncated: bool,
    pub marked: bool,
}

fn special(ch: char) -> bool {
    ch.is_control() || matches!(ch as u32,
        0x00A0 | 0x00AD | 0x034F | 0x061C | 0x115F | 0x1160 | 0x17B4 | 0x17B5 |
        0x180B..=0x180F | 0x2000..=0x200F | 0x2028..=0x202F | 0x205F..=0x206F |
        0x3000 | 0x3164 | 0xFE00..=0xFE0F | 0xFEFF | 0xFFA0 | 0xFFF9..=0xFFFB |
        0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A | 0xE0000..=0xE007F | 0xE0100..=0xE01EF)
}

pub(super) fn scan(text: &str) -> Scan {
    let mut result = Scan { preview: String::new(), count: 0, positions: Vec::new(),
        truncated: false, marked: text.contains(MARKER) || text.contains(GENERATED_MARKER) };
    for (index, ch) in text.chars().enumerate() {
        let found = special(ch);
        if found {
            result.count += 1;
            if result.positions.len() < 32 { result.positions.push((index + 1, ch as u32)); }
        }
        if index >= PREVIEW { result.truncated = true; continue; }
        if found {
            result.preview.push_str(&format!("⟦U+{:04X}⟧", ch as u32));
            if ch == '\n' { result.preview.push('\n'); }
        } else { result.preview.push(ch); }
    }
    result
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Origin {
    pub model: String,
    pub target: Option<&'static str>,
}

pub(super) fn cleanup(source: &str, selected: &[usize]) -> String {
    source.chars().enumerate().filter_map(|(index, ch)| {
        let remove = index < PREVIEW && selected.contains(&(index + 1))
            && matches!(ch, '\u{200B}' | '\u{FEFF}');
        (!remove).then_some(ch)
    }).collect()
}

impl Origin {
    pub fn marked_copy(&self, text: &str) -> String {
        let model = scan(&self.model).preview;
        match self.target {
            Some(target) => format!("{MARKER}\nRequested model: {model}\nTarget: {target}\n\n{text}"),
            None => format!("{GENERATED_MARKER}\nRequested model: {model}\n\n{text}"),
        }
    }
}

#[cfg(test)]
mod tests;
