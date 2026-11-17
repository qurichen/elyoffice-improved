use super::*;

const XML: &str = r#"<o:document xmlns:o="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:d="http://purl.org/dc/elements/1.1/" xmlns:t="urn:oasis:names:tc:opendocument:xmlns:text:1.0" o:mimetype="application/vnd.oasis.opendocument.text"><o:meta><d:creator>Chen &amp; team</d:creator><d:rights>© owner</d:rights></o:meta><o:body><o:text><t:p>中&#x202E;文</t:p></o:text></o:body></o:document>"#;

#[test]
fn fodt_reads_namespaced_metadata_and_entities_without_rewriting() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("example.fodt");
    std::fs::write(&path, XML).unwrap();
    let report = inspect(&path).unwrap();
    assert!(
        report
            .metadata
            .iter()
            .any(|(name, value)| name == "dc:creator" && value == "Chen & team")
    );
    assert!(
        report
            .metadata
            .iter()
            .any(|(name, value)| name == "dc:rights" && value == "© owner")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|hit| hit.code == '\u{202E}' && hit.kind == Kind::Bidi && hit.node > 0)
    );
    assert!(report.findings.iter().all(|hit| !hit.editable));
    let bidi = report
        .findings
        .iter()
        .find(|hit| hit.code == '\u{202E}')
        .unwrap();
    assert_eq!(&XML.as_bytes()[bidi.byte..bidi.byte + 2], b"&#");
    assert!(
        report
            .export_copy(&dir.path().join("wrong.txt"), &[0])
            .is_err()
    );
    assert_eq!(
        report
            .export_copy(&dir.path().join("wrong.txt"), &[0])
            .unwrap_err()
            .to_string(),
        "marks.fodt_readonly"
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), XML);
}

#[test]
fn fodt_rejects_dtd_and_malformed_xml_and_reports_signatures() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("signed.fodt");
    let signed = XML.replace(
        "<o:meta>",
        "<o:meta><s:Signature xmlns:s=\"http://www.w3.org/2000/09/xmldsig#\"/>",
    );
    std::fs::write(&path, signed).unwrap();
    assert_eq!(inspect(&path).unwrap().blocked, Some("marks.protected"));
    for bad in [
        format!("<!DOCTYPE x SYSTEM 'https://invalid.example/x'>{XML}"),
        XML.replace("</t:p>", "</t:wrong>"),
        format!("{XML}{XML}"),
        "<root/>".into(),
    ] {
        std::fs::write(&path, bad).unwrap();
        assert!(inspect(&path).is_err());
    }
}

#[test]
fn xml_metadata_names_and_unsupported_versions_are_not_misinterpreted() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("names.fodt");
    let xml = XML
        .replace("<d:creator>", "<d:marks.io>")
        .replace("</d:creator>", "</d:marks.io>");
    std::fs::write(&source, &xml).unwrap();
    assert!(
        inspect(&source)
            .unwrap()
            .metadata
            .iter()
            .any(|(key, _)| key == "dc:marks.io")
    );
    std::fs::write(&source, format!("<?xml version=\"1.1\"?>{XML}")).unwrap();
    assert!(inspect(&source).is_err());
}
