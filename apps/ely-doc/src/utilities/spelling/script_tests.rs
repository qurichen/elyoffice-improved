use super::*;
use crate::tests::{docs,settle,with_window};
use gpui::{Entity,TestAppContext};

fn body(text: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
<office:styles><style:default-style style:family="paragraph"><style:text-properties fo:font-size="16pt" fo:language="en" fo:country="US" style:language-asian="en" style:country-asian="US"/></style:default-style></office:styles>
<office:body><office:text><text:p>{text}</text:p></office:text></office:body></office:document>"#)
}

pub(super) fn open(cx: &mut TestAppContext, dir: &std::path::Path, text: &str) -> Entity<Docs> {
    let docs=docs(cx,dir).expect("built engine required");let path=dir.join("script.fodt");
    std::fs::write(&path,body(text)).unwrap();
    with_window(cx,&docs,|d,_,cx|d.open_file(path,cx));
    settle(cx,|app|docs.read(app).active_tab().is_some_and(|t|t.view.read(app).settled()));docs
}

pub(super) fn red(cx: &mut TestAppContext, docs: &Entity<Docs>) -> usize {
    cx.update(|app| {
        let d=docs.read(app);let t=d.active_tab().unwrap();let mut w=d.core.worker.lock().unwrap();
        let tile=t.doc.paint_tile(&mut w,(0,0,10000,7000),(1000,700)).unwrap();
        tile.pixels.chunks_exact(4).filter(|p|p[2]>140 && p[2]>p[0].saturating_add(65) && p[2]>p[1].saturating_add(65)).count()
    })
}

fn set_enabled(cx: &mut TestAppContext, docs: &Entity<Docs>, enabled: bool) {
    with_window(cx, docs, |docs, window, cx| {
        if enabled {
            docs.on_spelling_enable(&EnableSpelling, window, cx);
        } else {
            docs.on_spelling_disable(&DisableSpelling, window, cx);
        }
    });
    let expected = if enabled { "true" } else { "false" };
    settle(cx, |app| {
        let view = docs.read(app).active_tab().unwrap().view.read(app);
        view.settled() && view.state(".uno:SpellOnline") == Some(expected)
    });
}

pub(super) fn wait_for_underline(cx: &mut TestAppContext, docs: &Entity<Docs>, baseline: usize) -> usize {
    let mut pixels = 0;
    for _ in 0..50 {
        pixels = red(cx, docs);
        if pixels > baseline + 5 {
            break;
        }
        cx.executor().run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    pixels
}

#[test]
fn english_dictionary_does_not_mark_chinese_and_other_asian_text_as_english_errors() {
    for text in ["这是一段正确的中文文字。", "中文𠀀𰀀，数字123。", "中文hello世界", "中文don't世界", "中文can’t世界", "中文かなカナ한글ㄅ"] {
        let dir=tempfile::tempdir().unwrap();let mut cx=TestAppContext::single();
        let _quit=ely_ui::testing::quit_on_drop(&cx);let docs=open(&mut cx,dir.path(),text);
        set_enabled(&mut cx, &docs, false);
        let baseline = red(&mut cx, &docs);
        set_enabled(&mut cx, &docs, true);
        let enabled = wait_for_underline(&mut cx, &docs, baseline);
        assert_eq!(enabled, baseline, "unexpected English spelling underline on {text}");
        cx.update(|app|assert!(!docs.read(app).active_tab().unwrap().dirty(app)));
    }
}

#[test]
fn english_errors_remain_visible_in_plain_and_mixed_text_and_off_clears_them() {
    for text in ["qqqqqqq end", "中文qqqqqqq世界", "中文 wrongggg hello"] {
        let dir=tempfile::tempdir().unwrap();let mut cx=TestAppContext::single();
        let _quit=ely_ui::testing::quit_on_drop(&cx);let docs=open(&mut cx,dir.path(),text);
        set_enabled(&mut cx, &docs, false);
        let baseline = red(&mut cx, &docs);
        set_enabled(&mut cx, &docs, true);
        assert!(wait_for_underline(&mut cx, &docs, baseline) > baseline + 5, "English error was hidden: {text}");
        set_enabled(&mut cx, &docs, false);
        assert_eq!(red(&mut cx, &docs), baseline, "off must remove English error underlines");
    }
}
