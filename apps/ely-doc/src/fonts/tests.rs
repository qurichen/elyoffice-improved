use crate::tests::*;
use ely_office::prelude::*;
use gpui::TestAppContext;

fn fixture(style: &str) -> String {
    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<office:document xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" office:version="1.3" office:mimetype="application/vnd.oasis.opendocument.text">
<office:font-face-decls>
 <style:font-face style:name="ArialStyled" svg:font-family="Arial" style:font-adornments="{style}"/>
 <style:font-face style:name="Unknown" svg:font-family="ElyMissingFamily123"/>
</office:font-face-decls>
<office:automatic-styles>
 <style:style style:name="T1" style:family="text"><style:text-properties style:font-name="ArialStyled" style:font-style-name="{style}"/></style:style>
 <style:style style:name="T2" style:family="text"><style:text-properties style:font-name="Unknown"/></style:style>
</office:automatic-styles>
<office:body><office:text><text:p><text:span text:style-name="T1">Arial test ABC</text:span> <text:span text:style-name="T2">missing</text:span></text:p></office:text></office:body>
</office:document>"#)
}

fn missing(style: &str) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let mut cx = TestAppContext::single();
    let _quit = ely_ui::testing::quit_on_drop(&cx);
    let docs = docs(&mut cx, dir.path()).expect("built LOK required");
    let path = dir.path().join("font.fodt");
    std::fs::write(&path, fixture(style)).unwrap();
    with_window(&mut cx, &docs, |docs, _, cx| docs.open_file(path, cx));
    settle(&cx, |app| docs.read(app).active_tab().is_some_and(|tab|
        tab.view.read(app).missing_fonts().iter().any(|font| font.contains("ElyMissingFamily123"))));
    cx.update(|app| docs.read(app).active_tab().unwrap().view.read(app).missing_fonts().to_vec())
}

#[test]
fn installed_arial_regular_is_not_reported_missing_with_an_explicit_style() {
    assert_eq!(missing("Regular"), ["ElyMissingFamily123"]);
}

#[test]
fn an_unavailable_style_is_still_reported_even_when_its_family_is_installed() {
    let missing = missing("ElyMissingStyle123");
    assert!(missing.iter().any(|font| font == "Arial/ElyMissingStyle123"), "{missing:?}");
    assert!(missing.iter().any(|font| font == "ElyMissingFamily123"));
}

#[test]
fn installed_aptos_is_listed_and_does_not_produce_a_missing_family_warning() {
    let dir=tempfile::tempdir().unwrap();let mut cx=TestAppContext::single();
    let _quit=ely_ui::testing::quit_on_drop(&cx);
    let docs=docs(&mut cx,dir.path()).expect("built engine required");
    let path=dir.path().join("aptos.fodt");
    std::fs::write(&path,fixture("Regular").replace("ArialStyled","AptosStyled").replace("Arial","Aptos")).unwrap();
    with_window(&mut cx,&docs,|d,_,cx|d.open_file(path,cx));
    settle(&cx,|app|docs.read(app).active_tab().is_some_and(|t|t.view.read(app).missing_fonts().iter().any(|f|f.contains("ElyMissingFamily123"))));
    cx.update(|app| {
        let d=docs.read(app);let t=d.active_tab().unwrap();
        assert_eq!(t.view.read(app).missing_fonts(),["ElyMissingFamily123"]);
        let mut w=d.core.worker.lock().unwrap();
        let fonts=w.values(&t.doc,".uno:CharFontName").unwrap();
        assert!(ely_lok::commands::fonts(&fonts).unwrap().iter().any(|name|name=="Aptos"));
    });
}
