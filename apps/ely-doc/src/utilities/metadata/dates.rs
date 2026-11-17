use std::io;

pub(super) fn value(name: &str, text: &str) -> io::Result<String> {
    let mut value = text.to_string();
    if matches!(name, "CreationDate" | "ModificationDate") {
        value = text.trim().to_string();
        if value.len() == 10 {
            value.push_str("T00:00:00Z");
        } else if value.is_ascii() && matches!(value.len(), 19 | 20) {
            if value.as_bytes()[10] == b' ' {
                value.replace_range(10..11, "T");
            }
            if value.len() == 19 {
                value.push('Z');
            }
        }
    }
    ely_lok::metadata::validate(name, &value)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_dates_normalize_to_explicit_utc_without_changing_other_fields() {
        for (input, expected) in [
            ("2024-02-29", "2024-02-29T00:00:00Z"),
            ("2024-02-29 12:34:56", "2024-02-29T12:34:56Z"),
            ("2024-02-29T12:34:56", "2024-02-29T12:34:56Z"),
            (" 2024-02-29T12:34:56Z ", "2024-02-29T12:34:56Z"),
            ("", ""),
        ] {
            assert_eq!(value("CreationDate", input).unwrap(), expected);
            assert_eq!(value("ModificationDate", input).unwrap(), expected);
        }
        assert_eq!(value("Title", "  title  ").unwrap(), "  title  ");
        for input in ["2025-02-29", "2024-02-30 10:00:00", "2024-01-01 24:00:00", "2024/01/01", "中2024-01-01"] {
            assert!(value("CreationDate", input).is_err(), "{input}");
        }
    }
}
