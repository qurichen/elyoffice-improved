use super::transcribe::plan;

#[test]
fn transcription_keeps_complete_unicode_characters_and_line_breaks() {
    let (parts, delay) = plan("中e\u{301}👨‍👩‍👧‍👦\r\n尾\t", "240").unwrap();
    assert_eq!(parts, ["中", "e\u{301}", "👨‍👩‍👧‍👦", "\n", "尾", "\t"]);
    assert_eq!(delay, std::time::Duration::from_millis(250));
    assert_eq!(
        plan("a", "1").unwrap().1,
        std::time::Duration::from_secs(60)
    );
    assert_eq!(
        plan("a", "3000").unwrap().1,
        std::time::Duration::from_millis(20)
    );
}

#[test]
fn transcription_rejects_invalid_speed_size_and_control_characters() {
    for speed in ["0", "3001", "-1", "1.5", "abc", ""] {
        assert!(plan("text", speed).is_err());
    }
    for text in ["", "\0", "\u{1b}", "\u{8}"] {
        assert!(plan(text, "240").is_err());
    }
    assert!(plan(&"中".repeat(21846), "240").is_err());
    assert!(plan(&"a".repeat(65536), "240").is_ok());
}
