import base64
import contextlib
import importlib.metadata
import io
import json
import sys
from ely_marks import inspect_bytes, clean_bytes
from marks_common import MAX_FILE, digest, fail


def process(request):
    if request.get("protocol") != 1:
        fail("marks.protocol")
    action = request.get("action")
    encoded = request.get("data", "")
    if not isinstance(encoded, str) or len(encoded) > MAX_FILE * 4 // 3 + 16:
        fail("marks.limit")
    try:
        data = base64.b64decode(encoded, validate=True)
    except ValueError:
        fail("marks.protocol")
    if len(data) > MAX_FILE:
        fail("marks.limit")
    if action == "detect":
        from marks_detectors import detect
        config = request.get("options", {})
        if not isinstance(config, dict):
            fail("marks.protocol")
        config = dict(config)
        config["image"] = data
        return {"detection": detect(request.get("family"), config)}
    fmt = request.get("format")
    report = inspect_bytes(fmt, data)
    if action == "inspect":
        return {"report": report}
    if action not in ("preview", "clean"):
        fail("marks.protocol")
    selected = request.get("selected")
    if not isinstance(selected, list) or not all(isinstance(k, str) for k in selected) or not selected:
        fail("marks.empty")
    output = clean_bytes(fmt, data, selected)
    after = inspect_bytes(fmt, output)
    items = {item["id"]: item for item in report["findings"] + report["properties"]}
    changes = []
    for key in selected:
        item = items[key]
        if key.startswith("m:"):
            changes.append(f"Remove metadata field {item['name']} at {item['position']}: {item['value'][:256]}")
        else:
            changes.append(f"{item['location']}: U+{ord(item['code']):04X} -> {'U+0020' if item['kind'] == 'Space' else 'removed'}")
    display = "\n".join(changes) + "\n\nBody after selected changes (first 8192 characters):\n" + after["body"][:8192]
    answer = {"preview": display, "sha256": digest(output), "report": after}
    if action == "clean":
        answer["data"] = base64.b64encode(output).decode("ascii")
    return answer


def main():
    sys.stdin.reconfigure(encoding="utf-8")
    sys.stdout.reconfigure(encoding="utf-8")
    try:
        raw = sys.stdin.buffer.read(48 * 1024 * 1024 + 1)
        if len(raw) > 48 * 1024 * 1024:
            fail("marks.limit")
        request = json.loads(raw)
        with contextlib.redirect_stdout(io.StringIO()):
            result = process(request)
        answer = {"protocol": 1, "ok": True, **result}
    except ValueError as error:
        message = str(error)
        answer = {"protocol": 1, "ok": False, "error": message if message.startswith("marks.") else "marks.backend_failed"}
    except Exception as error:
        sys.stderr.write(type(error).__name__ + "\n")
        answer = {"protocol": 1, "ok": False, "error": "marks.backend_failed"}
    print(json.dumps(answer, ensure_ascii=False))


if __name__ == "__main__":
    main()
