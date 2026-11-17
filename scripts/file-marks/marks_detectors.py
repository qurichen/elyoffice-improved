def unable(method, reason):
    return {"method": method, "status": "unable", "reason": reason, "metrics": {},
            "scope": "No conclusion about AI authorship or unrelated watermark schemes"}


def detect(family, request):
    schemes = {"text": "kgw-simple1-gpt2", "pixels": "dwt-dct"}
    expected = schemes.get(family)
    supplied = request.get("scheme", expected)
    if expected is None or supplied != expected:
        return unable(str(supplied), "unsupported scheme")
    try:
        if family == "text":
            if request.get("key") in (None, ""):
                return unable(expected, "scheme key is required")
            from marks_kgw import run
        else:
            if not request.get("payload_hex"):
                return unable(expected, "expected payload is required; blind decoded bits do not prove a watermark")
            from marks_pixels import run
        return run(request)
    except (ImportError, ModuleNotFoundError):
        return unable(expected, "local backend dependency unavailable")
    except (ValueError, OSError, RuntimeError):
        return unable(expected, "backend could not validate the supplied input or parameters")
