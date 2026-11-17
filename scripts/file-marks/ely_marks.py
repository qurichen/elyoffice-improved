from marks_common import MAX_FILE, fail


def document(fmt, data):
    if len(data) > MAX_FILE:
        fail("marks.limit")
    if fmt in ("docx", "odt"):
        from marks_package import Package
        return Package(fmt, data)
    if fmt == "pdf":
        from marks_pdf import PDF
        return PDF(data)
    if fmt in ("png", "jpg", "jpeg", "webp"):
        from marks_picture import Picture
        return Picture(fmt, data)
    fail("marks.unsupported")


def inspect_bytes(fmt, data):
    return document(fmt, data).result


def clean_bytes(fmt, data, selected):
    parsed = document(fmt, data)
    if parsed.result["blocked"]:
        fail(parsed.result["blocked"])
    if not selected:
        return data
    return parsed.clean(selected)
