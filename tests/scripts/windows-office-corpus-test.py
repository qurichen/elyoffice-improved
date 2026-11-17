#!/usr/bin/env python3
"""Controls for the independent corpus checker."""

import runpy
import tempfile
import unittest
from pathlib import Path
from xml.etree.ElementTree import fromstring
from zipfile import ZipFile


corpus = runpy.run_path(str(Path(__file__).with_name("windows-office-corpus.py")))
W, S, R, REL = (corpus[name][1:-1] for name in ("W", "S", "R", "REL"))


def word_package(path, first_note="1", second_note="2", first_header="head1", second_header="head2"):
    with ZipFile(path, "w") as package:
        package.writestr("[Content_Types].xml", "<Types/>")
        package.writestr("_rels/.rels", f'<Relationships xmlns="{REL}"><Relationship Id="doc" Type="x/officeDocument" Target="word/document.xml"/></Relationships>')
        package.writestr("word/_rels/document.xml.rels", f'<Relationships xmlns="{REL}">'
                         '<Relationship Id="notes" Type="x/footnotes" Target="footnotes.xml"/>'
                         '<Relationship Id="head1" Type="x/header" Target="header1.xml"/>'
                         '<Relationship Id="head2" Type="x/header" Target="header2.xml"/></Relationships>')
        package.writestr("word/document.xml", f'<w:document xmlns:w="{W}" xmlns:r="{R}"><w:body>'
                         f'<w:p><w:pPr><w:sectPr><w:headerReference w:type="default" r:id="{first_header}"/></w:sectPr></w:pPr>'
                         f'<w:r><w:t>First</w:t><w:footnoteReference w:id="{first_note}"/></w:r></w:p>'
                         f'<w:p><w:r><w:t>Second</w:t><w:footnoteReference w:id="{second_note}"/></w:r></w:p>'
                         f'<w:sectPr><w:headerReference w:type="default" r:id="{second_header}"/></w:sectPr></w:body></w:document>')
        package.writestr("word/footnotes.xml", f'<w:footnotes xmlns:w="{W}">'
                         '<w:footnote w:id="1"><w:p><w:r><w:t>First note</w:t></w:r></w:p></w:footnote>'
                         '<w:footnote w:id="2"><w:p><w:r><w:t>Second note</w:t></w:r></w:p></w:footnote></w:footnotes>')
        for index in (1, 2):
            package.writestr(f"word/header{index}.xml", f'<w:hdr xmlns:w="{W}"><w:p><w:r><w:t>Header {index}</w:t></w:r></w:p></w:hdr>')


class CorpusTests(unittest.TestCase):
    def test_word_run_split_and_inserted_break(self):
        read = corpus["doc_paragraph"]
        one = fromstring(f'<w:p xmlns:w="{W}"><w:r><w:t>AlphaBeta</w:t></w:r></w:p>')
        split = fromstring(f'<w:p xmlns:w="{W}"><w:r><w:t>Alpha</w:t></w:r><w:r><w:t>Beta</w:t></w:r></w:p>')
        broken = fromstring(f'<w:p xmlns:w="{W}"><w:r><w:t>Alpha</w:t><w:br/><w:t>Beta</w:t></w:r></w:p>')
        self.assertEqual(read(one), read(split))
        self.assertNotEqual(read(one), read(broken))

    def test_swapped_note_and_header_bindings_are_detected(self):
        with tempfile.TemporaryDirectory() as temp:
            a, b = Path(temp) / "a.docx", Path(temp) / "b.docx"
            word_package(a)
            word_package(b, "2", "1", "head2", "head1")
            changes = corpus["differences"](corpus["snapshot"](a), corpus["snapshot"](b))
            self.assertEqual({c["field"] for c in changes}, {"note text bindings", "section header and footer bindings"})

    def test_storage_changes_can_keep_values_equal(self):
        read = corpus["cell_value"]
        shared = fromstring(f'<c xmlns="{S}" t="s"><v>0</v></c>')
        inline = fromstring(f'<c xmlns="{S}" t="inlineStr"><is><t>001</t></is></c>')
        numeric = fromstring(f'<c xmlns="{S}"><v>1.0</v></c>')
        integer = fromstring(f'<c xmlns="{S}"><v>1</v></c>')
        self.assertEqual(read(shared, ["001"]), read(inline, []))
        self.assertEqual(read(numeric, []), read(integer, []))
        self.assertNotEqual(read(inline, []), read(integer, []))

    def test_removed_formula_with_preserved_cache_is_detected(self):
        cells = {"B1": ("number", 3)}
        before = {"Sheet1 cells": cells, "Sheet1 formula definitions": {"B1": ("1+2", {})}}
        after = {"Sheet1 cells": cells, "Sheet1 formula definitions": {}}
        self.assertEqual(corpus["differences"](before, after), [
            {"field": "Sheet1 formula definitions", "changed_positions": 1, "first_positions": ["B1"]}
        ])

    def test_macro_and_external_packages_are_rejected(self):
        with tempfile.TemporaryDirectory() as temp:
            for name, content in (
                ("word/vbaProject.bin", "stub"),
                ("word/_rels/document.xml.rels", f'<Relationships xmlns="{REL}"><Relationship TargetMode="External"/></Relationships>'),
            ):
                path = Path(temp) / "input.docx"
                with ZipFile(path, "w") as package:
                    package.writestr("[Content_Types].xml", "<Types/>")
                    package.writestr(name, content)
                with ZipFile(path) as package, self.assertRaises(ValueError):
                    corpus["inspect_package"](path, package)


if __name__ == "__main__":
    unittest.main()
