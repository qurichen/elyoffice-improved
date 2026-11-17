"""Adapted KGW simple_1 detector; Apache-2.0, see sources and LICENSES.

Based on jwkirchenbauer/lm-watermarking 82922516930c02f8aa322765defdb5863d07a00e.
Keeps CPU randperm, simple_1 seeding, unique-bigram scoring and z statistic.
No model inference, normalizers, style scoring or universal authorship claim.
"""
import hashlib
import math
import sys
from pathlib import Path
from marks_detectors import unable

TOKENIZER_SHA = "8414cab924d8b9b33013f0d221c5862f365ee9be39c5c2bfae8a5a9e970478a6"
SCHEME = "kgw-simple1-gpt2"


def score(ids, vocabulary_size, key, gamma=0.25):
    import torch
    torch.set_num_threads(2)
    pairs = set(zip(ids, ids[1:]))
    generator = torch.Generator(device="cpu")
    green = 0
    for previous, current in sorted(pairs):
        generator.manual_seed(key * previous)
        selected = torch.randperm(vocabulary_size, generator=generator)[:int(vocabulary_size * gamma)]
        green += int(bool((selected == current).any()))
    count = len(pairs)
    z = (green - gamma * count) / math.sqrt(count * gamma * (1 - gamma)) if count else None
    return {"unique_bigrams": count, "green_tokens": green, "z_score": z,
            "p_value": 0.5 * math.erfc(z / math.sqrt(2)) if z is not None else None}


def run(request):
    from tokenizers import Tokenizer
    key = int(request["key"])
    if not 0 < key < 2**32:
        return unable(SCHEME, "key must be an unsigned nonzero 32-bit scheme seed")
    if request.get("language") != "en":
        return unable(SCHEME, "this configuration was validated only for English with the GPT-2 tokenizer")
    text = request.get("text", "")
    if not isinstance(text, str) or len(text.encode()) > 65536:
        return unable(SCHEME, "text is missing or exceeds the supported sample limit")
    path = Path(sys.prefix) / "assets/gpt2/tokenizer.json"
    if not path.is_file():
        return unable(SCHEME, "matching local tokenizer unavailable; no automatic download")
    if hashlib.sha256(path.read_bytes()).hexdigest() != TOKENIZER_SHA:
        return unable(SCHEME, "tokenizer version does not match this scheme configuration")
    tokenizer = Tokenizer.from_file(str(path))
    ids = tokenizer.encode(text, add_special_tokens=False).ids
    if ids and ids[0] == 50256:
        ids = ids[1:]
    unique = len(set(zip(ids, ids[1:])))
    if unique < 64:
        return unable(SCHEME, f"sample too short: {unique} unique bigrams; at least 64 required")
    if len(ids) > 8192:
        return unable(SCHEME, "sample exceeds 8192 tokens")
    metrics = score(ids, 50257, key)
    metrics.update({"tokens": len(ids), "characters": len(text), "gamma": 0.25, "threshold_z": 4.0})
    return {"method": SCHEME, "status": "detected" if metrics["z_score"] >= 4.0 else "not_detected_under_scheme",
            "reason": "Only meaningful for this exact tokenizer, seed, seeding scheme and sampling assumptions",
            "metrics": metrics, "tokenizer": "openai-community/gpt2", "tokenizer_sha256": TOKENIZER_SHA,
            "key": "provided; not logged", "normalizers": [], "ignore_repeated_bigrams": True,
            "model_inference_required": False, "validated_language": "en",
            "scope": "Not a detector of Claude, ChatGPT, Gemini or generic AI authorship"}
