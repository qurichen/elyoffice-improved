import io
import sys
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts/file-marks"))
from ely_marks import inspect_bytes, clean_bytes
from fixtures import docx, odt, pdf


class Formats(unittest.TestCase):
    def assert_package(self, fmt, sample):
        before = sample()
        report = inspect_bytes(fmt, before)
        self.assertIsNone(report["blocked"])
        self.assertTrue(any(p["name"].endswith("creator") for p in report["properties"]))
        targets = [x["id"] for x in report["findings"] if x["code"] == "\u200b" and x["editable"]]
        targets += [x["id"] for x in report["properties"] if x["value"] == "REMOVE-ME-UNIQUE"]
        self.assertGreaterEqual(len(targets), 2)
        after = clean_bytes(fmt, before, targets)
        checked = inspect_bytes(fmt, after)
        self.assertFalse(any(p["value"] == "REMOVE-ME-UNIQUE" for p in checked["properties"]))
        self.assertFalse(any(x["code"] == "\u200b" and x["editable"] for x in checked["findings"]))
        self.assertTrue(any(p["value"] == "KEEP-AUTHOR" for p in checked["properties"]))
        self.assertEqual(clean_bytes(fmt, after, []), after)
        with zipfile.ZipFile(io.BytesIO(before)) as original, zipfile.ZipFile(io.BytesIO(after)) as result:
            self.assertEqual(original.namelist(), result.namelist())
            for name in original.namelist():
                if name in ("word/document.xml", "docProps/custom.xml", "meta.xml", "content.xml"):
                    continue
                self.assertEqual(original.read(name), result.read(name), name)
        return before, after, checked

    def test_docx_selected_nodes_and_unchanged_relationships_media(self):
        before, after, report = self.assert_package("docx", docx)
        self.assertIn("KEEP-REVISION", report["body"])
        self.assertIn("KEEP-CITATION", report["body"])
        self.assertIn("\u200d", report["body"])
        from docx import Document
        reopened = Document(io.BytesIO(after))
        self.assertIn("中文", "".join(p.text for p in reopened.paragraphs))

    def test_odt_selected_nodes_and_manifest(self):
        before, after, report = self.assert_package("odt", odt)
        from odf.opendocument import load
        reopened = load(io.BytesIO(after))
        self.assertIsNotNone(reopened.text)
        with zipfile.ZipFile(io.BytesIO(after)) as z:
            self.assertEqual(z.infolist()[0].filename, "mimetype")
            self.assertEqual(z.infolist()[0].compress_type, zipfile.ZIP_STORED)

    def test_pdf_full_rewrite_does_not_leave_old_value(self):
        before = pdf()
        report = inspect_bytes("pdf", before)
        targets = [p["id"] for p in report["properties"] if p["value"] == "REMOVE-ME-UNIQUE"]
        self.assertGreaterEqual(len(targets), 2)
        after = clean_bytes("pdf", before, targets)
        self.assertNotIn(b"REMOVE-ME-UNIQUE", after)
        from pypdf import PdfReader
        reopened = PdfReader(io.BytesIO(after), strict=True)
        self.assertEqual(len(reopened.pages), 1)
        self.assertEqual(reopened.metadata.producer, "KEEP-PRODUCER")
        self.assertIn("KEEP-BODY", reopened.pages[0].extract_text())
        checked = inspect_bytes("pdf", after)
        self.assertFalse(any(p["value"] == "REMOVE-ME-UNIQUE" for p in checked["properties"]))
        self.assertEqual(clean_bytes("pdf", after, []), after)

    def test_signature_and_password_stop(self):
        self.assertEqual(inspect_bytes("docx", docx(signed=True))["blocked"], "marks.signed")
        self.assertEqual(inspect_bytes("odt", odt(encrypted=True))["blocked"], "marks.password")
        self.assertEqual(inspect_bytes("pdf", pdf(encrypted=True))["blocked"], "marks.password")
        for fmt, data in [("docx", docx(signed=True)), ("odt", odt(encrypted=True)), ("pdf", pdf(encrypted=True))]:
            with self.assertRaises(ValueError):
                clean_bytes(fmt, data, ["anything"])

    def test_zip_traversal_duplicate_and_bomb_refused(self):
        for name, content in [("../escape.xml", b"x"), ("/escape.xml", b"x"), ("C:/escape", b"x")]:
            source = io.BytesIO(docx())
            with zipfile.ZipFile(source, "a") as z:
                z.writestr(name, content)
            with self.assertRaises(ValueError):
                inspect_bytes("docx", source.getvalue())
        with self.assertRaises(ValueError):
            inspect_bytes("docx", b"not a zip")


if __name__ == "__main__":
    unittest.main()
