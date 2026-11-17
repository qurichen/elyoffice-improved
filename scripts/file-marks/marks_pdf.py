import collections
import io
import pikepdf
from lxml import etree as ET
from marks_common import fail, report, field, xml, serialize, remove_node, validate_selection, digest

RDF = "http://www.w3.org/1999/02/22-rdf-syntax-ns#"


def streams(document):
    result = []
    metadata = document.Root.get("/Metadata")
    ignored = metadata.objgen if isinstance(metadata, pikepdf.Stream) else None
    seen, pending, budget, count = set(), [document.trailer], 0, 0
    while pending:
        obj = pending.pop()
        if not isinstance(obj, (pikepdf.Dictionary, pikepdf.Array, pikepdf.Stream)):
            continue
        if obj.is_indirect:
            if obj.objgen in seen:
                continue
            seen.add(obj.objgen)
        count += 1
        if count > 100000:
            fail("marks.limit")
        if isinstance(obj, pikepdf.Array):
            pending.extend(obj)
        else:
            pending.extend(value for key, value in obj.items() if key != "/Prev")
        if isinstance(obj, pikepdf.Stream) and obj.objgen != ignored:
            try:
                data = obj.read_bytes()
            except pikepdf.PdfError:
                data = obj.read_raw_bytes()
            budget += len(data)
            if budget > 128 * 1024 * 1024:
                fail("marks.limit")
            result.append(digest(data))
    return collections.Counter(result)


class PDF:
    def __init__(self, data):
        self.result, self.nodes = report("pdf"), {}
        self.original = data
        try:
            self.pdf = pikepdf.Pdf.open(io.BytesIO(data), attempt_recovery=False)
        except pikepdf.PasswordError:
            self.result["blocked"] = "marks.password"
            return
        except (pikepdf.PdfError, ValueError, RuntimeError):
            fail("marks.corrupt")
        if self.pdf.is_encrypted:
            self.result["blocked"] = "marks.password"
            return
        if self.pdf.check_pdf_syntax():
            fail("marks.corrupt")
        if len(self.pdf.objects) > 100000 or len(self.pdf.pages) > 10000:
            fail("marks.limit")
        if self.pdf.Root.get("/Perms"):
            self.result["blocked"] = "marks.protected"
        for obj in self.pdf.objects:
            if isinstance(obj, pikepdf.Dictionary):
                if "/ByteRange" in obj or obj.get("/FT") == pikepdf.Name.Sig or obj.get("/Type") == pikepdf.Name.Sig:
                    self.result["blocked"] = "marks.signed"
        info = self.pdf.trailer.get("/Info")
        if isinstance(info, pikepdf.Dictionary):
            for name in sorted(info.keys()):
                value = info[name]
                editable = isinstance(value, (pikepdf.String, pikepdf.Name)) or isinstance(value, (str, int, float, bool))
                key = "m:pdf:Info:" + name
                field(self.result, key, name, str(value), f"PDF trailer/Info{name}", editable)
                self.nodes[key] = ("info", name)
        self.xmp = None
        metadata = self.pdf.Root.get("/Metadata")
        if metadata is not None:
            if not isinstance(metadata, pikepdf.Stream):
                fail("marks.corrupt")
            try:
                self.xmp_bytes = metadata.read_bytes()
            except pikepdf.PdfError:
                fail("marks.corrupt")
            self.xmp = xml(self.xmp_bytes)
            if b"http://c2pa.org" in self.xmp_bytes or b"c2pa:manifest" in self.xmp_bytes:
                self.result["blocked"] = self.result["blocked"] or "marks.provenance"
            for description in self.xmp.iter(f"{{{RDF}}}Description"):
                for name, value in description.attrib.items():
                    if name == f"{{{RDF}}}about":
                        continue
                    position = self.xmp.getroottree().getpath(description) + "/@" + name
                    key = "m:pdf:XMP:" + position
                    field(self.result, key, name, value, "PDF Root/Metadata#" + position)
                    self.nodes[key] = ("attribute", (description, name))
                for node in description:
                    if not isinstance(node.tag, str):
                        continue
                    path = self.xmp.getroottree().getpath(node)
                    key = "m:pdf:XMP:" + path
                    field(self.result, key, node.tag, "".join(node.itertext()), "PDF Root/Metadata#" + path)
                    self.nodes[key] = ("node", node)
        self.result["coverage"] = [
            "PDF DocumentInfo and root XMP only; body text is not reconstructed from content-stream bytes",
            "Attachments, embedded image metadata, page metadata, comments and annotations are retained, not cleaned",
            "Copy is fully rewritten by pikepdf/qpdf; structural object numbering and trailer IDs may change",
        ]
        self.result["notes"] = [f"PDF pages: {len(self.pdf.pages)}", "Signature structures are detected conservatively; signature validity is not asserted"]

    def clean(self, selected):
        choices = validate_selection(self.result, selected)
        expected_fields = collections.Counter((p["name"], p["value"]) for p in self.result["properties"] if p["id"] not in selected)
        original_streams = streams(self.pdf)
        original_info = {str(p["name"]): p["value"] for p in self.result["properties"] if p["id"].startswith("m:pdf:Info:")}
        xmp_changed = False
        removed_info = set()
        for key in selected:
            category, target = self.nodes[key]
            if category == "info":
                del self.pdf.docinfo[target]
                removed_info.add(target)
            elif category == "attribute":
                node, name = target
                del node.attrib[name]
                xmp_changed = True
            else:
                remove_node(target)
                xmp_changed = True
        if xmp_changed:
            self.pdf.Root.Metadata.write(serialize(self.xmp, self.xmp_bytes))
        out = io.BytesIO()
        self.pdf.save(out, fix_metadata_version=False, compress_streams=False,
                      recompress_flate=False, object_stream_mode=pikepdf.ObjectStreamMode.disable,
                      normalize_content=False, deterministic_id=True)
        data = out.getvalue()
        checked = PDF(data)
        if checked.result["blocked"] or checked.pdf.check_pdf_syntax() or streams(checked.pdf) != original_streams:
            fail("marks.verify")
        if len(checked.pdf.pages) != len(self.pdf.pages):
            fail("marks.verify")
        if collections.Counter((p["name"], p["value"]) for p in checked.result["properties"]) != expected_fields:
            fail("marks.verify")
        for name, value in original_info.items():
            if name not in removed_info and str(checked.pdf.docinfo.get(name)) != value:
                fail("marks.verify")
        if "/Prev" in checked.pdf.trailer or not data.rstrip().endswith(b"%%EOF"):
            fail("marks.pdf_rewrite")
        for obj in checked.pdf.objects:
            if not isinstance(obj, pikepdf.Dictionary) or obj is checked.pdf.docinfo:
                continue
            for name in removed_info:
                if name in obj and str(obj[name]) == original_info[name]:
                    fail("marks.pdf_residual")
        return data
