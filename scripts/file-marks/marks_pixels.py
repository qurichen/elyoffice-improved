"""DWT-DCT decoder adapted from ShieldMnt/invisible-watermark (MIT).

Source maxDct.py at 68d0376d94a4701ed240af0841ec12e00676e325.
Only decoding is provided. Fixed scales [0,36,36], Haar DWT and 4x4 blocks.
"""
import io
import math
from marks_detectors import unable

SCHEME = "dwt-dct"


def decode(bgr, length):
    import cv2
    import numpy as np
    import pywt
    row, col, _ = bgr.shape
    yuv = cv2.cvtColor(bgr, cv2.COLOR_BGR2YUV)
    frame, _ = pywt.dwt2(yuv[:row // 4 * 4, :col // 4 * 4, 1], "haar")
    scores = [[] for _ in range(length)]
    number = 0
    for i in range(frame.shape[0] // 4):
        for j in range(frame.shape[1] // 4):
            block = frame[i * 4:i * 4 + 4, j * 4:j * 4 + 4]
            position = int(np.argmax(abs(block.flatten()[1:]))) + 1
            value = abs(block[position // 4][position % 4])
            scores[number % length].append(int(value % 36 > 18))
            number += 1
    if any(not values for values in scores):
        raise ValueError("not enough carrier blocks")
    return [int(np.array(values).mean() * 255 > 127) for values in scores]


def run(request):
    import cv2
    import numpy as np
    from PIL import Image
    payload = bytes.fromhex(request["payload_hex"])
    if not 4 <= len(payload) <= 16:
        return unable(SCHEME, "expected payload must contain 4 to 16 bytes")
    raw = request.get("image")
    if not isinstance(raw, bytes):
        return unable(SCHEME, "image bytes are required")
    with Image.open(io.BytesIO(raw)) as source:
        width, height = source.size
        if width * height < 256 * 256 or min(width, height) < 256:
            return unable(SCHEME, "image too small for the supported DWT-DCT configuration")
        if width * height > 16 * 1024 * 1024:
            return unable(SCHEME, "image exceeds the pixel budget")
        if source.mode not in ("RGB", "RGBA", "L"):
            return unable(SCHEME, "unsupported colour mode")
        rgb = np.array(source.convert("RGB"))
    bits = decode(cv2.cvtColor(rgb, cv2.COLOR_RGB2BGR), len(payload) * 8)
    expected = np.unpackbits(np.frombuffer(payload, dtype=np.uint8)).tolist()
    matched = sum(a == b for a, b in zip(bits, expected))
    threshold = math.ceil(len(bits) * 0.95)
    return {"method": SCHEME, "status": "detected" if matched >= threshold else "not_detected_under_scheme",
            "reason": "Comparison with the user-supplied payload for one specific algorithm; not generic watermark detection",
            "metrics": {"matching_bits": matched, "total_bits": len(bits), "threshold_bits": threshold,
                        "width": width, "height": height},
            "parameters": {"wavelet": "haar", "scales": [0, 36, 36], "block": 4},
            "payload": "provided; not logged", "model_required": False,
            "scope": "Does not assess SynthID, Stable Signature, StegaStamp or unrelated encodings"}
