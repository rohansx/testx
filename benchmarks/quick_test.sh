#!/usr/bin/env bash
# Quick smoke test: does UI-TARS load and respond to a screenshot?
set -euo pipefail

MODEL_NAME="${1:-ui-tars-1.5-7b}"
SCREENSHOT_DIR="$(dirname "$0")/screenshots"

echo "=== Quick Smoke Test ==="
echo "Model: $MODEL_NAME"
echo ""

# Check VRAM before
echo "VRAM before:"
nvidia-smi --query-gpu=memory.used,memory.free --format=csv,noheader
echo ""

# Pick first available screenshot
IMG=$(find "$SCREENSHOT_DIR" -name "*.png" -type f 2>/dev/null | head -1)
if [ -z "$IMG" ]; then
    echo "No screenshots found. Run capture_screenshots.py first."
    exit 1
fi

echo "Using screenshot: $(basename "$IMG")"
echo "Sending to $MODEL_NAME..."
echo ""

START=$(date +%s%N)
ollama run "$MODEL_NAME" \
    "You are a QA testing agent. Given this screenshot, identify the main interactive elements (buttons, inputs, links) and return their approximate coordinates as [x1, y1, x2, y2] in a 0-1000 normalized range. List up to 5 elements." \
    --images "$IMG" --verbose 2>&1
END=$(date +%s%N)

echo ""
echo "---"
ELAPSED_MS=$(( (END - START) / 1000000 ))
echo "Inference time: ${ELAPSED_MS}ms"
echo ""
echo "VRAM after:"
nvidia-smi --query-gpu=memory.used,memory.free --format=csv,noheader
