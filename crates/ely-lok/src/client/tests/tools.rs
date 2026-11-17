use super::input::{open, saved};
use super::*;
use crate::{menu, review};

const TEXT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
 <office:body><office:text><text:p>The cat saw a Cat and a dog. Teh cat ran wiht cats.</text:p></office:text></office:body>
</office:document>"#;

const WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// Runs a search and returns its matches.
fn search(worker: &mut Worker, doc: &Doc, seen: &mut Events, id: &str, values: &[&str]) {
    let before = seen.searched;
    worker
        .run(doc, id, values)
        .unwrap_or_else(|error| panic!("{id}: {error}"));
    *seen = poll_until(worker, doc, seen, WAIT, |seen| seen.searched > before);
    assert!(seen.searched > before, "{id} reports an outcome");
}

/// Right-clicks at a point and returns the kernel's menu.
fn menu(worker: &mut Worker, doc: &Doc, seen: &mut Events, (x, y): (i32, i32)) -> Option<String> {
    click(worker, doc, x, y);
    for kind in [0, 1] {
        let event = Mouse {
            kind,
            x,
            y,
            count: 1,
            buttons: 4,
            modifiers: 0,
        };
        worker.post_mouse(doc, event).expect("the click posts");
    }
    *seen = poll_until(worker, doc, seen, WAIT, |seen| seen.menu.is_some());
    seen.menu.take()
}

#[test]
fn find_counts_steps_and_replaces() {
    if install().is_none() {
        eprintln!("SKIP: no pinned LOK build");
        return;
    }
    let (dir, mut worker, doc) = open(TEXT);
    click(&mut worker, &doc, 150, 150);
    let mut seen = Events::default();
    let find = |all: &'static str, case: &'static str, word: &'static str| {
        ["cat", "false", all, case, word, "1"]
    };
    search(
        &mut worker,
        &doc,
        &mut seen,
        "find.run",
        &find("1", "256", "0"),
    );
    assert_eq!(seen.found.len(), 4, "any case, inside words too");
    search(
        &mut worker,
        &doc,
        &mut seen,
        "find.run",
        &find("1", "0", "0"),
    );
    assert_eq!(seen.found.len(), 3, "match case");
    search(
        &mut worker,
        &doc,
        &mut seen,
        "find.run",
        &find("1", "256", "16"),
    );
    assert_eq!(seen.found.len(), 3, "whole words");
    let all = seen.found.clone();
    search(
        &mut worker,
        &doc,
        &mut seen,
        "find.run",
        &find("0", "256", "16"),
    );
    assert_eq!(seen.found, all[..1], "next selects the first");
    search(
        &mut worker,
        &doc,
        &mut seen,
        "find.run",
        &["zebra", "false", "0", "256", "0", "1"],
    );
    assert!(
        seen.found.is_empty(),
        "no match is an outcome, not an error"
    );
    let replace = ["Cat", "false", "3", "0", "16", "1", "Lion"];
    worker
        .run(&doc, "find.replace", &replace)
        .expect("replace all");
    let counts = review::counts(&worker.values(&doc, ".uno:WordCount").expect("counts"))
        .expect("counts parse");
    assert_eq!((counts.words, counts.selected_words), (13, 0));
    let text = saved(&dir, &mut worker, &doc, "found.fodt");
    assert!(
        text.contains("The cat saw a Lion and a dog."),
        "only the cased whole word goes"
    );
}

#[test]
fn replace_all_is_bound_to_the_selected_text() {
    if install().is_none() {
        eprintln!("SKIP: no pinned LOK build");
        return;
    }
    let body = TEXT.replace(
        "<text:p>The cat saw a Cat and a dog. Teh cat ran wiht cats.</text:p>",
        "<text:p>猫 cat outside</text:p><text:p>cat before 猫 cat cats Cat</text:p><text:p>猫 cat after cat</text:p><text:p>猫 cat outside</text:p>",
    );
    let (dir, mut worker, doc) = open(&body);
    let replace = ["cat", "false", "3", "0", "6160", "1", "狗"];
    let run = |worker: &mut Worker, at: &Doc, values: &[&str]| {
        worker.run_all_at(at, &[("find.replace_selection", values)])
    };
    assert!(worker.run(&doc, "find.replace_selection", &replace).is_err());
    let at = worker.now(&doc).unwrap();
    assert!(run(&mut worker, &at, &replace).is_err(), "an empty range is rejected");

    let press = |worker: &mut Worker, key| worker.post_key(&doc, 0, key).unwrap();
    press(&mut worker, 1028 | 0x2000); // Ctrl+Home
    press(&mut worker, 1024); // Second paragraph
    for _ in "cat before ".chars() {
        press(&mut worker, 1027);
    }
    for _ in "猫 cat cats Cat\n猫 cat".chars() {
        press(&mut worker, 1027 | 0x1000);
    }
    assert_eq!(
        doc.selection_text(&mut worker).unwrap().replace("\r\n", "\n"),
        "猫 cat cats Cat\n猫 cat",
    );
    let at = worker.now(&doc).unwrap();
    let mut unsafe_flags = replace;
    unsafe_flags[4] = "16";
    assert!(run(&mut worker, &at, &unsafe_flags).is_err());
    assert!(worker.run_all_at(&at, &[("edit.select_all", &[]), ("find.replace_selection", &replace)]).is_err());
    let mut absent = replace;
    absent[0] = "outside";
    assert!(crate::is_nothing(&run(&mut worker, &at, &absent).unwrap_err()));
    assert!(crate::is_stale(&run(&mut worker, &at, &replace).unwrap_err()));

    let at = worker.now(&doc).unwrap();
    run(&mut worker, &at, &replace).expect("scoped replacement");
    let text = saved(&dir, &mut worker, &doc, "scoped.fodt");
    assert_eq!(text.matches("猫 cat outside").count(), 2);
    assert!(text.contains("cat before 猫 狗 cats Cat"), "{text}");
    assert!(text.contains("猫 狗 after cat"), "{text}");
    worker.run(&doc, "edit.undo", &[]).expect("one undo");
    let text = saved(&dir, &mut worker, &doc, "undone.fodt");
    assert!(text.contains("cat before 猫 cat cats Cat") && text.contains("猫 cat after cat"));
}

#[test]
fn selected_body_text_does_not_include_anchored_shapes() {
    if install().is_none() {
        eprintln!("SKIP: no pinned LOK build");
        return;
    }
    let body = r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
<office:body><office:text><text:p>selected body text<draw:rect draw:name="Box" text:anchor-type="paragraph" svg:x="5cm" svg:y="0cm" svg:width="4cm" svg:height="1cm"><text:p>shape-only-token</text:p></draw:rect></text:p><text:p>outside shape-only-token</text:p></office:text></office:body></office:document>"#;
    let (dir, mut worker, doc) = open(body);
    worker.post_key(&doc, 0, 1028 | 0x2000).unwrap();
    worker.post_key(&doc, 0, 1029 | 0x1000).unwrap();
    assert_eq!(doc.selection_text(&mut worker).unwrap(), "selected body text");
    let at = worker.now(&doc).unwrap();
    let error = worker.run_all_at(&at, &[(
        "find.replace_selection",
        &["shape-only-token", "false", "3", "0", "6144", "1", "unexpected"],
    )]).unwrap_err();
    assert!(crate::is_nothing(&error), "{error}");
    let text = saved(&dir, &mut worker, &doc, "shape.fodt");
    assert!(text.contains("draw:rect"), "fixture retained its shape");
    assert_eq!(text.matches("shape-only-token").count(), 2);
    assert!(!text.contains("unexpected"), "{text}");
}

#[test]
fn spelling_suggests_and_ignores() {
    if install().is_none() {
        eprintln!("SKIP: no pinned LOK build");
        return;
    }
    let (dir, mut worker, doc) = open(TEXT);
    click(&mut worker, &doc, 150, 150);
    let mut seen = Events::default();
    search(
        &mut worker,
        &doc,
        &mut seen,
        "find.run",
        &["Teh", "false", "0", "0", "0", "1"],
    );
    let (x, y, _, h) = seen.found[0];
    let json = menu(&mut worker, &doc, &mut seen, (x + 60, y + h / 2)).expect("a menu");
    let spelling = menu::read(&json)
        .expect("the menu parses")
        .spelling
        .expect("a spelling menu");
    let (_, rule) = spelling
        .suggestions
        .iter()
        .find(|(label, _)| label == "The")
        .expect("The is offered");
    worker
        .run(&doc, "spell.apply", &[rule])
        .expect("the suggestion applies");
    search(
        &mut worker,
        &doc,
        &mut seen,
        "find.run",
        &["wiht", "false", "0", "0", "0", "1"],
    );
    let (x, y, _, h) = seen.found[0];
    let json = menu(&mut worker, &doc, &mut seen, (x + 60, y + h / 2)).expect("a menu");
    assert!(menu::read(&json).expect("parses").spelling.is_some());
    worker
        .run(&doc, "spell.ignore_all", &["Spelling"])
        .expect("ignore all");
    let json = menu(&mut worker, &doc, &mut seen, (x + 60, y + h / 2)).expect("a menu");
    assert_eq!(
        menu::read(&json).expect("parses").spelling,
        None,
        "an ignored word is no longer wrong"
    );
    let text = saved(&dir, &mut worker, &doc, "spelled.fodt");
    assert!(text.contains("The cat ran wiht"), "the suggestion lands");
}

#[test]
fn spelling_supports_bundled_english_variants() {
    if install().is_none() {
        eprintln!("SKIP: no pinned LOK build");
        return;
    }
    let namespaces = r#"xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0""#;
    for country in ["US", "GB", "AU", "CA"] {
        let style = format!(
            r#"<office:styles><style:default-style style:family="paragraph"><style:text-properties fo:language="en" fo:country="{country}"/></style:default-style></office:styles>"#
        );
        let source = TEXT
            .replacen(
                "office:version=",
                &format!("{namespaces} office:version="),
                1,
            )
            .replacen("<office:body>", &format!("{style}<office:body>"), 1);
        let (_dir, mut worker, doc) = open(&source);
        let mut seen = Events::default();
        search(
            &mut worker,
            &doc,
            &mut seen,
            "find.run",
            &["Teh", "false", "0", "0", "0", "1"],
        );
        let (x, y, _, h) = seen.found[0];
        let json =
            menu(&mut worker, &doc, &mut seen, (x + 60, y + h / 2)).expect("the context menu");
        let spelling = menu::read(&json)
            .expect("a valid menu")
            .spelling
            .unwrap_or_else(|| panic!("en-{country} spelling is available"));
        assert!(
            spelling.suggestions.iter().any(|(label, _)| label == "The"),
            "en-{country} offers the bundled correction"
        );
    }
}

#[test]
fn compare_marks_changes_against_an_older_file() {
    if install().is_none() {
        eprintln!("SKIP: no pinned LOK build");
        return;
    }
    let (dir, mut worker, doc) = open(TEXT);
    let older = dir.path().join("older.fodt");
    let before = TEXT.replace("a dog", "a bird");
    std::fs::write(&older, &before).expect("the older file writes");
    worker
        .run(&doc, "doc.compare", &[&crate::file_url(&older), "true"])
        .expect("the compare runs");
    let changes = review::changes(
        &worker
            .values(&doc, ".uno:AcceptTrackedChanges")
            .expect("changes"),
    )
    .expect("changes parse");
    assert!(
        changes
            .iter()
            .any(|change| change.description.contains("dog")),
        "the newer words show as changes: {changes:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&older).expect("reads"),
        before,
        "the older file stays"
    );
}
