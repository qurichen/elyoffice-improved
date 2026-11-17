import hashlib
import re
from lxml import etree as ET

MAX_FILE = 32 * 1024 * 1024
MAX_EXPANDED = 128 * 1024 * 1024
MAX_PART = 16 * 1024 * 1024
MAX_ITEMS = 4096


def fail(reason):
    raise ValueError(reason)


def xml(data):
    if len(data) > MAX_PART:
        fail("marks.limit")
    parser = ET.XMLParser(resolve_entities=False, no_network=True, load_dtd=False,
                          remove_blank_text=False, strip_cdata=False, huge_tree=False)
    try:
        root = ET.fromstring(data, parser)
    except (ET.XMLSyntaxError, ValueError):
        fail("marks.corrupt")
    tree = root.getroottree()
    if tree.docinfo.doctype or any(isinstance(n, ET._Entity) for n in root.iter()):
        fail("marks.xml_entities")
    if max((len(list(n.iterancestors())) for n in root.iter() if isinstance(n.tag, str)), default=0) > 64:
        fail("marks.limit")
    return root


def serialize(root, original):
    declaration = original.lstrip(b"\xef\xbb\xbf \r\n\t").startswith(b"<?xml")
    header = original.lstrip(b"\xef\xbb\xbf \r\n\t").split(b"?>", 1)[0] if declaration else b""
    standalone = re.search(rb"standalone\s*=\s*['\"](yes|no)['\"]", header)
    options = {"standalone": standalone.group(1) == b"yes"} if standalone else {}
    data = ET.tostring(root.getroottree(), encoding="UTF-8", xml_declaration=declaration, **options)
    return (b"\xef\xbb\xbf" if original.startswith(b"\xef\xbb\xbf") else b"") + data


def kind(code):
    n = ord(code)
    if n == 0x061C or 0x200E <= n <= 0x200F or 0x202A <= n <= 0x202E or 0x2066 <= n <= 0x2069:
        return "Bidi"
    if n in (0x00A0, 0x1680, 0x202F, 0x205F, 0x3000) or 0x2000 <= n <= 0x200A:
        return "Space"
    ranges = ((0x115F, 0x1160), (0x17B4, 0x17B5), (0x180B, 0x180F),
              (0x200B, 0x200D), (0x2060, 0x2064), (0x206A, 0x206F), (0xFE00, 0xFE0F),
              (0xFFF9, 0xFFFB), (0x1BCA0, 0x1BCA3), (0x1D173, 0x1D17A),
              (0xE0000, 0xE007F), (0xE0100, 0xE01EF))
    if n in (0x00AD, 0x034F, 0x3164, 0xFEFF, 0xFFA0) or any(a <= n <= b for a, b in ranges):
        return "Hidden"
    if (n < 32 and code not in "\t\r\n") or 0x7F <= n <= 0x9F:
        return "Hidden"
    return None


def report(fmt):
    return {"format": fmt, "body": "", "findings": [], "properties": [], "total": 0,
            "blocked": None, "notes": [], "coverage": [], "detections": []}


def field(result, field_id, name, value, position, editable=True):
    if len(result["properties"]) >= 256 or len(value.encode()) > 65536:
        fail("marks.limit")
    item = {"id": field_id, "name": name, "value": value, "position": position,
            "editable": editable and result["blocked"] is None,
            "basis": "Parsed a format-defined metadata node; no authorship inference",
            "impact": "Removing this field may remove author, rights or source information; explicit selection required"}
    result["properties"].append(item)
    return item


def scan(result, source, position, node_number, editable=True):
    result["total"] += len(source)
    byte = 0
    line, column = 1, 1
    for offset, code in enumerate(source):
        category = kind(code)
        if category:
            if len(result["findings"]) >= MAX_ITEMS:
                fail("marks.limit")
            result["findings"].append({
                "id": f"t:{position}:{offset}", "code": code, "kind": category,
                "byte": byte, "line": line, "column": column, "node": node_number,
                "location": f"{position}, Unicode offset {offset}",
                "editable": bool(editable and result["blocked"] is None and
                                 (category == "Space" or code in "\u200b\ufeff")),
                "context": source[max(0, offset - 8):offset + 16],
            })
        byte += len(code.encode())
        if code == "\n":
            line, column = line + 1, 1
        else:
            column += 1


def remove_node(node):
    parent = node.getparent()
    if parent is None:
        fail("marks.invalid_selection")
    if node.tail:
        previous = node.getprevious()
        if previous is None:
            parent.text = (parent.text or "") + node.tail
        else:
            previous.tail = (previous.tail or "") + node.tail
    parent.remove(node)


def validate_selection(result, selected):
    if result["blocked"]:
        fail(result["blocked"])
    if len(selected) != len(set(selected)):
        fail("marks.invalid_selection")
    choices = {x["id"]: x for x in result["findings"] + result["properties"]}
    for key in selected:
        if key not in choices or not choices[key]["editable"]:
            fail("marks.invalid_selection")
    return choices


def digest(data):
    return hashlib.sha256(data).hexdigest()
