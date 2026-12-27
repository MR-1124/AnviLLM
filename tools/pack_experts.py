#!/usr/bin/env python3
"""Pack an expert recording for the brain view: pack_experts.py moe_sample.jsonl experts.bin

Input: one JSON object per model step and layer with "step", "layer", "tokens", "on_gpu"
and "copied". Output: "AXR1", then for each record one byte each for: 1 if a new step starts
here, layer, number on the GPU, number copied in, followed by the expert ids.
"""
import json
import sys

out = bytearray(b"AXR1")
step = None
with open(sys.argv[1]) as lines:
    for line in lines:
        record = json.loads(line)
        gpu, copied = record["on_gpu"], record["copied"]
        out += bytes([record["step"] != step, record["layer"], len(gpu), len(copied), *gpu, *copied])
        step = record["step"]
with open(sys.argv[2], "wb") as file:
    file.write(out)
