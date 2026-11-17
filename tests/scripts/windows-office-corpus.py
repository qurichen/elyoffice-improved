#!/usr/bin/env python3
"""Preflight and independently compare the sampled parts of OOXML files."""

import argparse
import hashlib
import json
import re
import sys
from xml.etree.ElementTree import ParseError
from decimal import Decimal, InvalidOperation
from pathlib import Path, PurePosixPath
from zipfile import BadZipFile, ZipFile

from ooxml import REL, R, S, W, failures, main_part, on, related, rels, texts, xml

C = "{http://schemas.openxmlformats.org/drawingml/2006/chart}"
XDR = "{http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing}"
NOTES = {W + "footnoteReference": "footnotes", W + "endnoteReference": "endnotes",
         W + "commentReference": "comments"}
BLOCKED = re.compile(r"(^|/)(activex|embeddings|externallinks|customui|vbaproject[^/]*|connections\.xml)(/|$)", re.I)
SIZE = 25 * 1024 * 1024


def sha(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def inspect_package(path, archive):
    entries = archive.infolist()
    if path.stat().st_size > SIZE or len(entries) > 2000 or sum(e.file_size for e in entries) > 4 * SIZE:
        raise ValueError(f"{path.name}: exceeds corpus size limit")
    names = archive.namelist()
    if len(set(names)) != len(names):
        raise ValueError(f"{path.name}: duplicate ZIP entries")
    for name in names:
        part = PurePosixPath(name)
        if part.is_absolute() or ".." in part.parts or "\\" in name or BLOCKED.search(name):
            raise ValueError(f"{path.name}: disallowed package entry")
        if name.endswith(".rels") and any(
            rel.get("TargetMode", "").lower() == "external" for rel in xml(archive, name).iter(REL + "Relationship")
        ):
            raise ValueError(f"{path.name}: external relationship")
    types = xml(archive, "[Content_Types].xml")
    if any("macroenabled" in entry.get("ContentType", "").lower() for entry in types):
        raise ValueError(f"{path.name}: macro-enabled content type")


def verify_manifest(manifest):
    records = json.loads(manifest.read_text(encoding="utf-8-sig"))
    if not isinstance(records, list) or not 1 <= len(records) <= 20:
        raise ValueError("Corpus must name 1 to 20 samples")
    seen = set()
    for record in records:
        name = record["id"]
        path = Path(record["path"])
        if not re.fullmatch(r"[a-z][a-z0-9-]{0,47}", name) or name in seen:
            raise ValueError(f"Invalid or duplicate corpus id: {name}")
        if not path.is_absolute() or path.suffix.lower() not in (".docx", ".xlsx"):
            raise ValueError(f"{name}: expected an absolute DOCX or XLSX path")
        if sha(path) != record["sha256"].lower():
            raise ValueError(f"{name}: source hash differs")
        seen.add(name)
        with ZipFile(path) as archive:
            inspect_package(path, archive)
    return records


def doc_paragraph(p, notes=None):
    """Collect visible runs and explicit breaks, keeping nested paragraphs separate."""
    pieces = []

    def read(node):
        if node.tag in (W + "del", W + "p"):
            return
        if node.tag == W + "t":
            pieces.append(node.text or "")
        elif node.tag == W + "tab":
            pieces.append("\t")
        elif node.tag in (W + "br", W + "cr"):
            pieces.append(("break", node.get(W + "type", "textWrapping")))
        elif notes is not None and node.tag in NOTES:
            kind = NOTES[node.tag]
            pieces.append((kind, notes[kind][node.get(W + "id")]))
        else:
            for child in node:
                read(child)

    for child in p:
        read(child)
    # Splitting a run does not change the text.
    result = []
    for piece in pieces:
        if isinstance(piece, str) and result and isinstance(result[-1], str):
            result[-1] += piece
        else:
            result.append(piece)
    return result


def paragraphs(node):
    return [doc_paragraph(p) for p in node.iter(W + "p")]


def word_property(node, path, default):
    prop = node.find("/".join(W + name for name in path.split("/")))
    return default if prop is None else prop.get(W + "val", default)


def grids(node):
    return [
        [[(word_property(cell, "tcPr/gridSpan", "1"),
           word_property(cell, "tcPr/vMerge", "continue") if cell.find(f"{W}tcPr/{W}vMerge") is not None else "")
          for cell in row.findall(W + "tc")]
         for row in table.findall(W + "tr")]
        for table in node.iter(W + "tbl")
    ]


def text_part(node):
    return paragraphs(node), grids(node)


def document(archive, part):
    root = xml(archive, part)
    body = root.find(W + "body")
    if body is None:
        raise ValueError("DOCX has no document body")
    styles = {}
    default_style = ""
    for target in related(archive, part, "styles"):
        for style in xml(archive, target).findall(W + "style"):
            if style.get(W + "type") != "paragraph":
                continue
            name = style.find(W + "name")
            identity = style.get(W + "styleId")
            styles[identity] = name.get(W + "val", identity) if name is not None else identity
            if style.get(W + "default") in ("1", "true"):
                default_style = styles[identity]

    result = {"body paragraphs": paragraphs(body)}
    result["paragraph styles"] = [
        styles.get(name, name)
        for p in body.iter(W + "p")
        for name in [word_property(p, "pPr/pStyle", default_style)]
    ]
    result["table grids"] = grids(body)
    layout_properties = {W + prop for prop in ("ind", "spacing", "jc", "outlineLvl")}
    result["direct paragraph layout"] = [
        [(node.tag, dict(node.attrib)) for props in p.findall(W + "pPr") for node in props
         if node.tag in layout_properties]
        for p in body.iter(W + "p")
    ]
    result["section page geometry"] = [
        [(node.tag, dict(node.attrib)) for node in section if node.tag in (W + "pgSz", W + "pgMar")]
        for section in body.iter(W + "sectPr")
    ]
    ids = rels(archive, part)
    bindings = []
    for section in body.iter(W + "sectPr"):
        references = []
        for ref in section:
            kind = {W + "headerReference": "header", W + "footerReference": "footer"}.get(ref.tag)
            if kind is not None:
                rel_kind, target = ids[ref.get(R + "id")]
                if rel_kind != kind:
                    raise ValueError("Section header/footer relationship kind differs")
                references.append((kind, ref.get(W + "type"), text_part(xml(archive, target))))
        bindings.append((on(section.find(W + "titlePg")), sorted(references, key=repr)))
    result["section header and footer bindings"] = bindings
    notes = {}
    for kind in ("header", "footer", "footnotes", "endnotes", "comments"):
        parts = []
        notes[kind] = {}
        for target in related(archive, part, kind):
            node = xml(archive, target)
            if kind in NOTES.values():
                for note in node:
                    if note.get(W + "type", "normal") == "normal":
                        content = text_part(note)
                        identity = note.get(W + "id")
                        if identity is None or identity in notes[kind]:
                            raise ValueError("Missing or duplicate note id")
                        notes[kind][identity] = content
                        parts.append(content)
            else:
                parts.append(text_part(node))
        result[kind] = sorted(parts, key=repr)
    result["note reference counts"] = [
        sum(1 for _ in body.iter(W + name)) for name in ("footnoteReference", "endnoteReference", "commentReference")
    ]
    result["note text bindings"] = [
        (index, doc_paragraph(p, notes))
        for index, p in enumerate(body.iter(W + "p"))
        if any(node.tag in NOTES for node in p.iter())
    ]
    result["body drawings"] = sum(1 for _ in body.iter(W + "drawing"))
    return result


def number(raw):
    if raw is None:
        return None
    value = Decimal(raw)
    if not value.is_finite():
        raise ValueError("Non-finite numeric cell")
    return value


def cell_value(cell, shared):
    kind = cell.get("t", "n")
    raw = cell.findtext(S + "v")
    if kind == "s":
        index = int(raw)
        if not 0 <= index < len(shared):
            raise ValueError("Invalid shared string index")
        return "text", shared[index]
    if kind == "inlineStr":
        return "text", texts(cell.find(S + "is"), S + "t")
    if kind == "str":
        return "text", raw
    if kind == "n":
        return "number", number(raw)
    return kind, raw


def book(archive, part):
    root = xml(archive, part)
    string_parts = related(archive, part, "sharedStrings")
    shared = [texts(si, S + "t") for name in string_parts for si in xml(archive, name).findall(S + "si")]
    props = root.find(S + "workbookPr")
    result = {"1904 date system": props is not None and props.get("date1904") in ("1", "true")}
    formats = ["builtin:0"]
    for name in related(archive, part, "styles"):
        style = xml(archive, name)
        custom = {f.get("numFmtId"): f.get("formatCode") for f in style.findall(f"{S}numFmts/{S}numFmt")}
        formats = [
            custom.get(f.get("numFmtId", "0"), "builtin:" + f.get("numFmtId", "0"))
            for f in style.findall(f"{S}cellXfs/{S}xf")
        ]
        formats = ["builtin:0" if value == "General" else value for value in formats]
    sheet_ids = rels(archive, part)
    sheets = root.findall(f"{S}sheets/{S}sheet")
    if not sheets:
        raise ValueError("XLSX has no worksheets")
    result["sheets"] = [(s.get("name"), s.get("state", "visible")) for s in sheets]
    for sheet in sheets:
        name = sheet.get("name")
        kind, target = sheet_ids[sheet.get(R + "id")]
        if kind != "worksheet":
            raise ValueError("Corpus supports regular worksheets")
        tree = xml(archive, target)
        cells = {}
        formulas = {}
        cell_formats = {}
        for cell in tree.findall(f"{S}sheetData/{S}row/{S}c"):
            f = cell.find(S + "f")
            kind, value = cell_value(cell, shared)
            if f is not None or value is not None:
                address = cell.get("r")
                if address is None or address in cells:
                    raise ValueError("Missing or duplicate worksheet cell address")
                cells[address] = (kind, value)
                if f is not None:
                    formulas[address] = (f.text, dict(f.attrib))
                if kind == "number":
                    index = int(cell.get("s", "0"))
                    if not 0 <= index < len(formats):
                        raise ValueError("Invalid cell style index")
                    cell_formats[address] = formats[index]
        result[f"{name} cells"] = cells
        result[f"{name} formula definitions"] = formulas
        result[f"{name} numeric formats"] = cell_formats
        result[f"{name} merges"] = sorted(c.get("ref") for c in tree.findall(f"{S}mergeCells/{S}mergeCell"))
        properties = tree.find(S + "sheetFormatPr")
        default_height = number(properties.get("defaultRowHeight")) if properties is not None else None
        result[f"{name} default row height"] = default_height
        result[f"{name} explicit row heights"] = {
            row.get("r"): height for row in tree.findall(f"{S}sheetData/{S}row")
            for height in [number(row.get("ht"))] if height is not None and height != default_height
        }
        charts = []
        anchors = 0
        for drawing in related(archive, target, "drawing"):
            anchors += sum(1 for node in xml(archive, drawing)
                           if node.tag in (XDR + "oneCellAnchor", XDR + "twoCellAnchor", XDR + "absoluteAnchor"))
            for chart in related(archive, drawing, "chart"):
                chart_xml = xml(archive, chart)
                plots = [node for area in chart_xml.iter(C + "plotArea") for node in area if node.tag.endswith("Chart")]
                charts.append([(plot.tag, [[ref.text for ref in series.iter(C + "f")]
                                          for series in plot.findall(C + "ser")])
                               for plot in plots])
        result[f"{name} chart series references"] = charts
        result[f"{name} drawing anchors"] = anchors
    return result


def snapshot(path):
    with ZipFile(path) as archive:
        inspect_package(path, archive)
        failures.clear()
        part = main_part(archive)
        if not part or failures:
            raise ValueError("Invalid main package relationship")
        result = document(archive, part) if path.suffix.lower() == ".docx" else book(archive, part)
        if failures:
            raise ValueError("A checked package relationship is missing")
        return result


def differences(before, after):
    changes = []
    for key in sorted(before.keys() | after.keys()):
        left, right = before.get(key), after.get(key)
        if left == right:
            continue
        change = {"field": key}
        if isinstance(left, dict) and isinstance(right, dict):
            positions = sorted(k for k in left.keys() | right.keys() if left.get(k) != right.get(k))
            change.update(changed_positions=len(positions), first_positions=positions[:12])
        elif isinstance(left, list) and isinstance(right, list):
            change.update(before_count=len(left), after_count=len(right))
        changes.append(change)
    return changes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    verify = sub.add_parser("verify")
    verify.add_argument("manifest", type=Path)
    compare = sub.add_parser("compare")
    for key in ("before", "after", "report"):
        compare.add_argument(key, type=Path)
    args = parser.parse_args()
    try:
        if args.command == "verify":
            print(json.dumps(verify_manifest(args.manifest), ensure_ascii=True))
        else:
            if args.before.suffix.lower() != args.after.suffix.lower():
                raise ValueError("Round-trip format differs")
            changes = differences(snapshot(args.before), snapshot(args.after))
            args.report.write_text(json.dumps({"status": "review" if changes else "match", "changes": changes},
                                              ensure_ascii=False, indent=2), encoding="utf-8")
    except (OSError, ValueError, KeyError, TypeError, AttributeError, BadZipFile, InvalidOperation, ParseError) as error:
        print(f"Corpus check failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
