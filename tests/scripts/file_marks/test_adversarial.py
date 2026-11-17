import io
import sys
import stat
import unittest
import warnings
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts/file-marks"))
from ely_marks import inspect_bytes, clean_bytes
from fixtures import archive, docx, odt, pdf


def parts(data):
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        return {name: z.read(name) for name in z.namelist()}


class Adversarial(unittest.TestCase):
    def test_complex_formula_fields_are_readonly_in_both_packages(self):
        values = parts(docx())
        field = '<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>FORMULA</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>FIELD\u200bVALUE</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>'
        values["word/document.xml"] = values["word/document.xml"].replace(b"</w:p>", field.encode()+b"</w:p>", 1)
        hits = inspect_bytes("docx", archive(values))["findings"]
        self.assertTrue(any("FIELD" in f["context"] for f in hits))
        self.assertTrue(all(not f["editable"] for f in hits if "FIELD" in f["context"]))
        values = parts(odt())
        expression = '<text:expression text:formula="of:=1+1">FIELD\u200bVALUE</text:expression>'
        values["content.xml"] = values["content.xml"].replace(b"</text:p>", expression.encode()+b"</text:p>", 1)
        hits = inspect_bytes("odt", archive(values))["findings"]
        self.assertTrue(any("FIELD" in f["context"] for f in hits))
        self.assertTrue(all(not f["editable"] for f in hits if "FIELD" in f["context"]))

    def test_literal_eof_in_pdf_body_is_preserved_and_not_mistaken_for_history(self):
        import pikepdf
        from pypdf import PdfReader
        document = pikepdf.open(io.BytesIO(pdf()))
        document.pages[0].Contents = document.make_stream(b"BT /F1 12 Tf 50 700 Td (KEEP-BODY %%EOF literal) Tj ET")
        out = io.BytesIO(); document.save(out, fix_metadata_version=False, compress_streams=False)
        before = out.getvalue(); report = inspect_bytes("pdf", before)
        selected = [p["id"] for p in report["properties"] if p["value"] == "REMOVE-ME-UNIQUE"]
        after = clean_bytes("pdf", before, selected)
        self.assertIn("KEEP-BODY %%EOF literal", PdfReader(io.BytesIO(after), strict=True).pages[0].extract_text())
        self.assertNotIn(b"REMOVE-ME-UNIQUE", after)
        self.assertNotIn("/Prev", pikepdf.open(io.BytesIO(after)).trailer)

    def test_encrypted_odt_binary_content_is_reported_as_password_not_corruption(self):
        values = parts(odt(encrypted=True))
        values["content.xml"] = b"\x9a\xc3\x00CIPHERTEXT-NOT-XML"
        report = inspect_bytes("odt", archive(values))
        self.assertEqual(report["blocked"], "marks.password")
        with self.assertRaisesRegex(ValueError, "marks.password"):
            clean_bytes("odt", archive(values), ["anything"])

    def test_document_level_processing_instructions_and_xml_standalone_preserved(self):
        values = parts(docx())
        values["word/document.xml"] = b'\xef\xbb\xbf<?xml version="1.0" encoding="UTF-8" standalone="yes"?><?keep-before data?>' + values["word/document.xml"] + b'<?keep-after data?>'
        before = archive(values)
        report = inspect_bytes("docx", before)
        selected = [f["id"] for f in report["findings"] if f["editable"] and f["code"] == "\u200b"]
        after = parts(clean_bytes("docx", before, selected))["word/document.xml"]
        self.assertTrue(after.startswith(b"\xef\xbb\xbf"))
        self.assertIn(b"standalone='yes'", after)
        self.assertIn(b"<?keep-before data?>", after)
        self.assertIn(b"<?keep-after data?>", after)

    def test_duplicate_symlink_and_actual_expansion_bomb(self):
        for name, mode in [("word/document.xml", 0), ("link", stat.S_IFLNK | 0o777)]:
            out = io.BytesIO(docx())
            with warnings.catch_warnings(), zipfile.ZipFile(out, "a") as z:
                warnings.simplefilter("ignore")
                info = zipfile.ZipInfo(name)
                info.create_system = 3
                info.external_attr = mode << 16
                z.writestr(info, b"../outside")
            with self.assertRaisesRegex(ValueError, "marks.zip_"):
                inspect_bytes("docx", out.getvalue())
        out = io.BytesIO(docx())
        with zipfile.ZipFile(out, "a", compression=zipfile.ZIP_DEFLATED) as z:
            with z.open("expanded.bin", "w") as stream:
                for _ in range(129):
                    stream.write(b"x" * 1024 * 1024)
        self.assertLess(len(out.getvalue()), 1024 * 1024)
        with self.assertRaisesRegex(ValueError, "marks.limit"):
            inspect_bytes("docx", out.getvalue())

    def test_entities_protection_signed_odt_and_bad_relationship(self):
        values = parts(docx())
        values["word/document.xml"] = b'<!DOCTYPE x [<!ENTITY e SYSTEM "file:///C:/secret">]><x>&e;</x>'
        with self.assertRaisesRegex(ValueError, "marks.xml_entities"):
            inspect_bytes("docx", archive(values))
        values = parts(docx())
        values["word/settings.xml"] = '<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:documentProtection w:enforcement="true"/></w:settings>'
        self.assertEqual(inspect_bytes("docx", archive(values))["blocked"], "marks.protected")
        values = parts(odt())
        values["META-INF/documentsignatures.xml"] = '<Signature xmlns="http://www.w3.org/2000/09/xmldsig#"/>'
        self.assertEqual(inspect_bytes("odt", archive(values))["blocked"], "marks.signed")
        values = parts(docx())
        values["_rels/.rels"] = values["_rels/.rels"].replace(b'word/document.xml', b'../outside.xml')
        with self.assertRaisesRegex(ValueError, "marks.zip_path|marks.corrupt"):
            inspect_bytes("docx", archive(values))

    def test_joiners_math_and_revisions_are_not_editable(self):
        values = parts(docx())
        values["word/document.xml"] = values["word/document.xml"].replace(b'KEEP-REVISION', 'KEEP\u200bREVISION'.encode()).replace(b'x+y', 'x\u200by'.encode())
        report = inspect_bytes("docx", archive(values))
        blocked = [x for x in report["findings"] if not x["editable"]]
        self.assertGreaterEqual(len(blocked), 3)
        for item in blocked:
            with self.assertRaisesRegex(ValueError, "marks.invalid_selection"):
                clean_bytes("docx", archive(values), [item["id"]])

    def test_pdf_signature_structure_refused(self):
        import pikepdf
        document = pikepdf.open(io.BytesIO(pdf()))
        document.Root.AcroForm = pikepdf.Dictionary(Fields=pikepdf.Array([
            document.make_indirect(pikepdf.Dictionary(FT=pikepdf.Name.Sig, T="Fixture signature"))]))
        out = io.BytesIO()
        document.save(out, fix_metadata_version=False)
        self.assertEqual(inspect_bytes("pdf", out.getvalue())["blocked"], "marks.signed")
        with self.assertRaisesRegex(ValueError, "marks.signed"):
            clean_bytes("pdf", out.getvalue(), ["anything"])

    def test_pdf_incremental_history_and_old_objects_are_not_recoverable(self):
        from pypdf import PdfReader
        import pikepdf
        initial = pdf()
        document = pikepdf.open(io.BytesIO(initial))
        number, generation = document.trailer.Info.objgen
        root_number, root_generation = document.Root.objgen
        previous = int(initial.rsplit(b"startxref", 1)[1].split()[0])
        entry = f"{number} {generation} obj\n<< /Author (CURRENT-REMOVE-UNIQUE) /Producer (KEEP-PRODUCER) >>\nendobj\n".encode()
        offset = len(initial)
        xref = offset + len(entry)
        tail = f"xref\n{number} 1\n{offset:010d} {generation:05d} n \ntrailer\n<< /Size {document.trailer.Size} /Root {root_number} {root_generation} R /Info {number} {generation} R /Prev {previous} >>\nstartxref\n{xref}\n%%EOF\n".encode()
        before = initial + entry + tail
        self.assertEqual(pikepdf.open(io.BytesIO(before), attempt_recovery=False).check_pdf_syntax(), [])
        self.assertGreater(before.count(b"%%EOF"), 1)
        self.assertIn(b"REMOVE-ME-UNIQUE", before)
        report = inspect_bytes("pdf", before)
        selected = [p["id"] for p in report["properties"] if "REMOVE" in p["value"]]
        after = clean_bytes("pdf", before, selected)
        self.assertEqual(after.count(b"%%EOF"), 1)
        self.assertNotIn(b"REMOVE-ME-UNIQUE", after)
        self.assertNotIn(b"CURRENT-REMOVE-UNIQUE", after)
        self.assertNotIn("/Prev", PdfReader(io.BytesIO(after), strict=True).trailer)
        import pikepdf
        reopened = pikepdf.open(io.BytesIO(after))
        for obj in reopened.objects:
            raw = obj.read_bytes() if isinstance(obj, pikepdf.Stream) else str(obj).encode()
            self.assertNotIn(b"REMOVE-ME-UNIQUE", raw)
            self.assertNotIn(b"CURRENT-REMOVE-UNIQUE", raw)
        self.assertIn("KEEP-BODY", PdfReader(io.BytesIO(after)).pages[0].extract_text())

    def test_pdf_unselected_rights_media_annotation_attachment_unchanged(self):
        import pikepdf
        from marks_pdf import streams
        document = pikepdf.open(io.BytesIO(pdf()))
        annotation = document.make_indirect(pikepdf.Dictionary(Type=pikepdf.Name.Annot, Subtype=pikepdf.Name.Text,
            Rect=pikepdf.Array([10, 10, 20, 20]), Contents="KEEP-COMMENT", T="KEEP-REVIEWER"))
        document.pages[0].Annots = pikepdf.Array([annotation])
        document.attachments["source.txt"] = b"KEEP-ATTACHMENT-AND-SOURCE"
        out = io.BytesIO(); document.save(out, fix_metadata_version=False)
        before = out.getvalue()
        report = inspect_bytes("pdf", before)
        selected = [p["id"] for p in report["properties"] if p["value"] == "REMOVE-ME-UNIQUE"]
        after = clean_bytes("pdf", before, selected)
        original = pikepdf.open(io.BytesIO(before)); checked = pikepdf.open(io.BytesIO(after))
        self.assertEqual(streams(original), streams(checked))
        self.assertEqual(str(checked.pages[0].Annots[0].Contents), "KEEP-COMMENT")
        self.assertEqual(checked.attachments["source.txt"].get_file().read_bytes(), b"KEEP-ATTACHMENT-AND-SOURCE")


if __name__ == "__main__":
    unittest.main()
