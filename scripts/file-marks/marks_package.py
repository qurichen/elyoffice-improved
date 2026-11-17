import copy
import collections
import io
import posixpath
import stat
import urllib.parse
import zipfile
from lxml import etree as ET
from marks_common import MAX_EXPANDED, MAX_FILE, MAX_PART, fail, xml, serialize, report, field, scan, remove_node, validate_selection

W = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
O = "urn:oasis:names:tc:opendocument:xmlns:office:1.0"
T = "urn:oasis:names:tc:opendocument:xmlns:text:1.0"
M = "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"
R = "http://schemas.openxmlformats.org/package/2006/relationships"


class Package:
    def __init__(self, fmt, data):
        self.format, self.parts, self.roots, self.nodes = fmt, {}, {}, {}
        self.result = report(fmt)
        if len(data) > MAX_FILE:
            fail("marks.limit")
        if data.startswith(b"\xd0\xcf\x11\xe0"):
            import olefile
            try:
                with olefile.OleFileIO(io.BytesIO(data)) as ole:
                    if ole.exists("EncryptedPackage") and ole.exists("EncryptionInfo"):
                        self.result["blocked"] = "marks.password"
                        return
            except OSError:
                pass
            fail("marks.not_package")
        try:
            self.archive = zipfile.ZipFile(io.BytesIO(data))
            infos = self.archive.infolist()
            if len(infos) > 2048:
                fail("marks.limit")
            budget, names = 0, set()
            for info in infos:
                name = info.filename
                chunks = name.rstrip("/").split("/")
                if not name or name.startswith("/") or "\\" in name or ":" in name or "\0" in name or any(x in ("", ".", "..") for x in chunks):
                    fail("marks.zip_path")
                if name.casefold() in names:
                    fail("marks.zip_duplicate")
                names.add(name.casefold())
                mode = stat.S_IFMT(info.external_attr >> 16)
                if mode not in (0, stat.S_IFREG, stat.S_IFDIR) or info.external_attr & 0x400:
                    fail("marks.zip_link")
                if info.flag_bits & 1:
                    self.result["blocked"] = "marks.password"
                    return
                if info.file_size > MAX_EXPANDED:
                    fail("marks.limit")
                value = bytearray()
                with self.archive.open(info) as stream:
                    while chunk := stream.read(65536):
                        budget += len(chunk)
                        if budget > MAX_EXPANDED:
                            fail("marks.limit")
                        value.extend(chunk)
                self.parts[name] = bytes(value)
        except (zipfile.BadZipFile, RuntimeError, NotImplementedError, OSError, EOFError):
            fail("marks.corrupt")
        if fmt == "odt" and "META-INF/manifest.xml" in self.parts:
            manifest = xml(self.parts["META-INF/manifest.xml"])
            if any(True for _ in manifest.iter(f"{{{M}}}encryption-data")):
                self.result["blocked"] = "marks.password"
                return
        for name, value in self.parts.items():
            if name.endswith((".xml", ".rels")):
                self.roots[name] = xml(value)
        lowered = [name.lower() for name in self.parts]
        if any(name.startswith("_xmlsignatures/") or name.endswith("signatures.xml") for name in lowered):
            self.result["blocked"] = "marks.signed"
        for root in self.roots.values():
            for node in root.iter():
                if not isinstance(node.tag, str):
                    continue
                local = ET.QName(node).localname
                if node.tag == "{http://www.w3.org/2000/09/xmldsig#}Signature":
                    self.result["blocked"] = "marks.signed"
                if local == "encryption-data":
                    self.result["blocked"] = "marks.password"
                if local in ("documentProtection", "writeProtection") and node.get(f"{{{W}}}enforcement", "1").lower() not in ("0", "false", "off"):
                    self.result["blocked"] = self.result["blocked"] or "marks.protected"
                if any(ET.QName(key).localname == "protected" and value.lower() == "true" for key, value in node.attrib.items()):
                    self.result["blocked"] = self.result["blocked"] or "marks.protected"
                if node.tag == f"{{{R}}}Relationship" and "digital-signature" in node.get("Type", ""):
                    self.result["blocked"] = "marks.signed"
        if fmt == "docx":
            self.docx()
        else:
            self.odt()
        self.result["coverage"] = [
            "Only declared document properties and eligible body text nodes; not an AI-origin test",
            "Embedded images, attachments, custom XML, comments, revisions, equations and styles are retained; embedded metadata is not cleaned",
        ]

    def property(self, part, node):
        path = node.getroottree().getpath(node)
        value = "".join(node.itertext()) or "; ".join(f"{k}={v}" for k, v in node.attrib.items())
        name = node.tag + (":" + node.get("name", node.get("{urn:oasis:names:tc:opendocument:xmlns:meta:1.0}name", "")))
        key = f"m:{part}:{path}"
        coupled = ET.QName(node).namespace == "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties" and ET.QName(node).localname in ("HeadingPairs", "TitlesOfParts")
        item = field(self.result, key, name.rstrip(":"), value, f"{part}#{path}", not coupled)
        if coupled:
            item["impact"] = "Correlated application structure property; inspected only to preserve paired counts and titles"
        self.nodes[key] = (part, node, None, None)

    def text(self, part, node, slot, editable):
        value = getattr(node, slot)
        if not value:
            return
        path = node.getroottree().getpath(node) + f"/{slot}()"
        position = f"{part}#{path}"
        start = len(self.result["findings"])
        scan(self.result, value, position, len(self.nodes) + 1, editable)
        for item in self.result["findings"][start:]:
            offset = int(item["id"].rsplit(":", 1)[1])
            self.nodes[item["id"]] = (part, node, slot, offset)
        self.result["body"] += value

    def target(self, relpart, target):
        parsed = urllib.parse.urlsplit(target)
        if parsed.scheme or parsed.netloc:
            fail("marks.zip_path")
        base = posixpath.dirname(posixpath.dirname(relpart))
        name = urllib.parse.unquote(parsed.path)
        resolved = posixpath.normpath(name.lstrip("/") if name.startswith("/") else posixpath.join(base, name))
        if resolved.startswith("../") or resolved not in self.parts:
            fail("marks.corrupt")
        return resolved

    def docx(self):
        if not all(name in self.parts for name in ("[Content_Types].xml", "_rels/.rels", "word/document.xml")):
            fail("marks.not_package")
        if self.roots["word/document.xml"].tag != f"{{{W}}}document":
            fail("marks.unsupported")
        if self.roots["_rels/.rels"].tag != f"{{{R}}}Relationships" or self.roots["[Content_Types].xml"].tag != "{http://schemas.openxmlformats.org/package/2006/content-types}Types":
            fail("marks.corrupt")
        main = [rel for rel in self.roots["_rels/.rels"] if rel.get("Type", "").endswith("/officeDocument")]
        if len(main) != 1 or main[0].get("TargetMode") == "External" or self.target("_rels/.rels", main[0].get("Target", "")) != "word/document.xml":
            fail("marks.unsupported")
        for part, root in self.roots.items():
            if part.endswith(".rels"):
                for rel in root:
                    if rel.get("TargetMode") != "External":
                        target = self.target(part, rel.get("Target", ""))
                        if part == "_rels/.rels" and rel.get("Type", "").endswith(("/core-properties", "/extended-properties", "/custom-properties")):
                            for node in self.roots.get(target, []):
                                if isinstance(node.tag, str):
                                    self.property(target, node)
        root = self.roots["word/document.xml"]
        forbidden = {f"{{{W}}}{x}" for x in ("ins", "del", "moveFrom", "moveTo", "fldSimple", "sdt")}
        field_depth = 0
        for node in root.iter():
            if not isinstance(node.tag, str):
                continue
            if node.tag == f"{{{W}}}fldChar":
                marker = node.get(f"{{{W}}}fldCharType")
                if marker == "begin":
                    field_depth += 1
                elif marker == "end":
                    field_depth = max(0, field_depth - 1)
            if node.tag in (f"{{{W}}}t", "{http://schemas.openxmlformats.org/officeDocument/2006/math}t"):
                editable = field_depth == 0 and node.tag == f"{{{W}}}t" and not any(a.tag in forbidden for a in node.iterancestors())
                self.text("word/document.xml", node, "text", editable)

    def odt(self):
        if self.parts.get("mimetype") != b"application/vnd.oasis.opendocument.text" or not all(x in self.parts for x in ("content.xml", "META-INF/manifest.xml")):
            fail("marks.not_package")
        first = self.archive.infolist()[0]
        if first.filename != "mimetype" or first.compress_type != zipfile.ZIP_STORED:
            fail("marks.corrupt")
        manifest = self.roots["META-INF/manifest.xml"]
        for entry in manifest:
            path = entry.get(f"{{{M}}}full-path", "")
            if path and path != "/" and not path.endswith("/") and path not in self.parts:
                fail("marks.corrupt")
        if "meta.xml" in self.roots:
            for meta in self.roots["meta.xml"].iter(f"{{{O}}}meta"):
                for node in meta:
                    if isinstance(node.tag, str):
                        self.property("meta.xml", node)
        root = self.roots["content.xml"]
        if root.tag != f"{{{O}}}document-content" or not any(True for _ in root.iter(f"{{{O}}}text")):
            fail("marks.unsupported")
        tracked = any(ET.QName(n).localname in ("change-start", "change-end", "tracked-changes") for n in root.iter() if isinstance(n.tag, str))
        for body in root.iter(f"{{{O}}}text"):
            for node in body.iter():
                if not isinstance(node.tag, str):
                    continue
                ancestors = list(node.iterancestors())
                fields = {"expression", "variable-set", "variable-input", "variable-get", "user-field-get", "user-field-input", "database-display", "sequence", "table-formula"}
                readonly = tracked or any(a.tag == f"{{{O}}}annotation" or "MathML" in str(a.tag) or
                    (ET.QName(a).namespace == T and ET.QName(a).localname in fields) for a in [node] + ancestors)
                self.text("content.xml", node, "text", not readonly)
                if node is not body:
                    self.text("content.xml", node, "tail", not readonly)

    def clean(self, selected):
        choices = validate_selection(self.result, selected)
        expected_properties = collections.Counter((p["name"], p["value"]) for p in self.result["properties"] if p["id"] not in selected)
        changed, grouped = set(), {}
        for key in selected:
            part, node, slot, offset = self.nodes[key]
            changed.add(part)
            if slot is None:
                remove_node(node)
            else:
                grouped.setdefault((part, node, slot), []).append((offset, choices[key]))
        for (_, node, slot), changes in grouped.items():
            text = getattr(node, slot)
            for offset, item in sorted(changes, key=lambda x: x[0], reverse=True):
                if text[offset] != item["code"]:
                    fail("marks.changed")
                text = text[:offset] + (" " if item["kind"] == "Space" else "") + text[offset + 1:]
            setattr(node, slot, text)
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w") as result:
            result.comment = self.archive.comment
            for info in self.archive.infolist():
                value = serialize(self.roots[info.filename], self.parts[info.filename]) if info.filename in changed else self.parts[info.filename]
                result.writestr(copy.copy(info), value)
        data = out.getvalue()
        checked = Package(self.format, data)
        if collections.Counter((p["name"], p["value"]) for p in checked.result["properties"]) != expected_properties:
            fail("marks.verify")
        for name in changed:
            if ET.tostring(self.roots[name], method="c14n", with_comments=True) != ET.tostring(checked.roots[name], method="c14n", with_comments=True):
                fail("marks.verify")
        with zipfile.ZipFile(io.BytesIO(data)) as result:
            if result.namelist() != self.archive.namelist():
                fail("marks.verify")
            for name in self.parts:
                if name not in changed and result.read(name) != self.parts[name]:
                    fail("marks.verify")
        return data
