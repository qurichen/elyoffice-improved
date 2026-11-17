import io
import sys
import unittest
from pathlib import Path
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "scripts/file-marks"))
from marks_detectors import detect


class Detectors(unittest.TestCase):
    def test_absence_of_key_or_payload_is_unable_not_unmarked(self):
        for family, request in [("text", {"text": "hello " * 100}), ("pixels", {})]:
            answer = detect(family, request)
            self.assertEqual(answer["status"], "unable")
            self.assertTrue(answer["reason"])

    def test_unknown_scheme_is_unable(self):
        answer = detect("text", {"scheme": "unknown", "key": 15485863, "text": "hello " * 100})
        self.assertEqual(answer["status"], "unable")
        self.assertIn("scheme", answer["reason"])

    def test_short_or_repeated_text_is_unable(self):
        for text in ["short", "one two " * 200]:
            answer = detect("text", {"scheme": "kgw-simple1-gpt2", "key": 15485863, "language": "en", "text": text})
            self.assertEqual(answer["status"], "unable")
            self.assertIn("short", answer["reason"])

    def test_small_image_is_unable(self):
        out = io.BytesIO()
        Image.new("RGB", (64, 64), "white").save(out, format="PNG")
        answer = detect("pixels", {"scheme": "dwt-dct", "payload_hex": "454c5931", "image": out.getvalue()})
        self.assertEqual(answer["status"], "unable")
        self.assertIn("small", answer["reason"])


if __name__ == "__main__":
    unittest.main()
