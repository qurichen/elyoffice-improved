import contextlib
import hashlib
import io
import json
from PIL import Image, ExifTags
from marks_common import fail, report, field


def display(value):
    if isinstance(value, bytes):
        return f"binary: {len(value)} bytes, SHA256 {hashlib.sha256(value).hexdigest()}"
    text = str(value)
    return text[:4096]


def credentials(data, mime):
    import c2pa
    settings = c2pa.Settings.from_dict({
        "core": {"allowed_network_hosts": []},
        "verify": {"remote_manifest_fetch": False, "ocsp_fetch": False, "verify_after_reading": True},
    })
    context = c2pa.Context(settings=settings)
    try:
        reader = c2pa.Reader.try_create(mime, io.BytesIO(data), context=context)
        if reader is None:
            return {"method": "c2pa-sdk", "status": "no_embedded_manifest",
                    "reason": "No embedded manifest found; remote references were not fetched", "metrics": {}}
        with reader:
            content = json.loads(reader.json())
            active = content.get("active_manifest")
            manifest = content.get("manifests", {}).get(active, {})
            return {"method": "c2pa-sdk", "status": "manifest_present",
                    "reason": "SDK validation result is reported separately; a claim is not proof of AI origin",
                    "metrics": {}, "validation_state": str(reader.get_validation_state()),
                    "active_manifest": active, "claim_generator": manifest.get("claim_generator"),
                    "validation_status": content.get("validation_status", []),
                    "remote_fetch": False, "ocsp_fetch": False}
    except c2pa.C2paError:
        return {"method": "c2pa-sdk", "status": "unable", "metrics": {},
                "reason": "Credential parsing or offline validation failed; no validity conclusion"}


def visible_candidates(rgb):
    from rapidocr_onnxruntime import RapidOCR
    import cv2
    import numpy as np
    with contextlib.redirect_stdout(io.StringIO()):
        detector = RapidOCR()
        result, _ = detector(np.array(rgb))
    rows = []
    for points, text, score in result or []:
        xs, ys = [p[0] for p in points], [p[1] for p in points]
        rows.append({"kind": "visible_text_or_wordmark_candidate", "text": text[:256],
                     "box": [int(min(xs)), int(min(ys)), int(max(xs)), int(max(ys))],
                     "ocr_score": float(score), "watermark_asserted": False})
        if len(rows) >= 128:
            break
    return {"method": "rapidocr-ppocrv3", "status": "candidates" if rows else "no_text_candidates",
            "metrics": {"regions": len(rows)}, "candidates": rows,
            "reason": "Text and wordmark candidates only; graphic logos are not semantically identified and are not asserted as watermarks"}


def graphic_candidates(rgb):
    import cv2
    import numpy as np
    gray = cv2.cvtColor(np.array(rgb), cv2.COLOR_RGB2GRAY)
    contours, _ = cv2.findContours(cv2.Canny(gray, 100, 200), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
    boxes = []
    area = rgb.width * rgb.height
    for contour in sorted(contours, key=cv2.contourArea, reverse=True):
        x, y, width, height = cv2.boundingRect(contour)
        if min(width, height) < 16 or not 256 <= width * height <= area * 0.35:
            continue
        boxes.append({"kind": "graphic_or_logo_candidate", "box": [x, y, x + width, y + height],
                      "basis": "closed edge contour and size rule; no semantic logo recognition", "watermark_asserted": False})
        if len(boxes) == 32:
            break
    return {"method": "opencv-graphic-regions", "status": "candidates" if boxes else "no_graphic_candidates",
            "reason": "Heuristic regions may be ordinary artwork, diagrams or logos; they do not establish a watermark",
            "metrics": {"regions": len(boxes)}, "candidates": boxes}


class Picture:
    def __init__(self, fmt, data):
        self.result = report(fmt)
        try:
            source = Image.open(io.BytesIO(data))
            if source.format not in ("PNG", "JPEG", "WEBP"):
                fail("marks.unsupported")
            if {"PNG": "png", "JPEG": "jpg", "WEBP": "webp"}[source.format] != ("jpg" if fmt == "jpeg" else fmt):
                fail("marks.unsupported")
            if source.width * source.height > 16 * 1024 * 1024:
                fail("marks.limit")
            if getattr(source, "n_frames", 1) != 1:
                fail("marks.image_frames")
            source.load()
        except (OSError, Image.DecompressionBombError):
            fail("marks.corrupt")
        mime = {"PNG": "image/png", "JPEG": "image/jpeg", "WEBP": "image/webp"}[source.format]
        self.result["blocked"] = "marks.image_readonly"
        for name, value in [("format", source.format), ("width", source.width), ("height", source.height), ("mode", source.mode)]:
            field(self.result, "image:" + name, name, str(value), "decoded image header", False)
        for name, value in source.info.items():
            field(self.result, "image:info:" + name, name, display(value), "image container field", False)
        for key, value in source.getexif().items():
            name = ExifTags.TAGS.get(key, str(key))
            field(self.result, "image:exif:" + str(key), name, display(value), "EXIF IFD", False)
        try:
            proof = credentials(data, mime)
        except ImportError:
            proof = {"method": "c2pa-sdk", "status": "unable", "reason": "C2PA library unavailable", "metrics": {}}
        try:
            visible = visible_candidates(source.convert("RGB"))
        except (ImportError, RuntimeError, ValueError, OSError):
            visible = {"method": "rapidocr-ppocrv3", "status": "unable", "reason": "Local OCR backend could not inspect this image", "metrics": {}}
        try:
            graphics = graphic_candidates(source.convert("RGB"))
        except (ImportError, RuntimeError, ValueError):
            graphics = {"method": "opencv-graphic-regions", "status": "unable", "reason": "Local graphic-region backend unavailable", "metrics": {}}
        self.result["detections"] = [proof, visible, graphics, {
            "method": "dwt-dct", "status": "unable", "reason": "Run pixel detection with an expected payload; metadata and OCR do not establish a pixel watermark", "metrics": {}}]
        self.result["coverage"] = [
            "Read-only image metadata and offline C2PA validation; no remote manifests, OCSP or trust downloads",
            "Visible text and heuristic graphic/logo regions are candidates only; logos are not semantically classified",
            "No image pixel modification, redraw, metadata removal or embedded-media rewrite is provided",
        ]
        source.close()

    def clean(self, selected):
        fail("marks.image_readonly")
