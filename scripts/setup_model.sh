#!/usr/bin/env bash
# Setup UI-TARS 1.5 7B Q4_K_M in ollama from local GGUF files.
set -euo pipefail

MODELS_DIR="$(cd "$(dirname "$0")/../models" && pwd)"
MODEL_NAME="ui-tars-1.5-7b"

echo "=== testx model setup ==="
echo ""

# Check files exist
GGUF="$MODELS_DIR/ui-tars-1.5-7b-q4_k_m.gguf"
MMPROJ="$MODELS_DIR/mmproj-ByteDance-Seed_UI-TARS-1.5-7B.gguf"

if [ ! -f "$GGUF" ]; then
    echo "ERROR: Model GGUF not found at $GGUF"
    echo "Download it first:"
    echo "  curl -L -o $GGUF https://huggingface.co/adriabama06/UI-TARS-1.5-7B-Q4_K_M-GGUF/resolve/main/ui-tars-1.5-7b-q4_k_m.gguf"
    exit 1
fi

if [ ! -f "$MMPROJ" ]; then
    echo "ERROR: Vision projector not found at $MMPROJ"
    echo "Download it first:"
    echo "  curl -L -o $MMPROJ https://huggingface.co/adriabama06/UI-TARS-1.5-7B-Q4_K_M-GGUF/resolve/main/mmproj-ByteDance-Seed_UI-TARS-1.5-7B.gguf"
    exit 1
fi

echo "Model GGUF: $(ls -lh "$GGUF" | awk '{print $5}')"
echo "Projector:  $(ls -lh "$MMPROJ" | awk '{print $5}')"
echo ""

# Check if model already exists in ollama
if ollama list 2>/dev/null | grep -q "$MODEL_NAME"; then
    echo "Model '$MODEL_NAME' already exists in ollama. Delete first? (y/N)"
    read -r ans
    if [[ "$ans" =~ ^[Yy]$ ]]; then
        ollama rm "$MODEL_NAME"
    else
        echo "Skipping model creation."
        exit 0
    fi
fi

# Create Modelfile
MODELFILE="$MODELS_DIR/Modelfile"
cat > "$MODELFILE" <<'EOF'
FROM ./ui-tars-1.5-7b-q4_k_m.gguf
PROJECTOR ./mmproj-ByteDance-Seed_UI-TARS-1.5-7B.gguf

TEMPLATE """{{- if .System }}<|im_start|>system
{{ .System }}<|im_end|>
{{ end }}<|im_start|>user
{{ if .Images }}{{ range .Images }}<image>{{ end }}{{ end }}{{ .Prompt }}<|im_end|>
<|im_start|>assistant
"""

PARAMETER stop "<|im_end|>"
PARAMETER temperature 0.1
PARAMETER num_ctx 4096
EOF

echo "Creating ollama model '$MODEL_NAME'..."
cd "$MODELS_DIR"
ollama create "$MODEL_NAME" -f Modelfile

echo ""
echo "Verifying model..."
ollama list | grep "$MODEL_NAME"

echo ""
echo "Done! Run the benchmark:"
echo "  python3 benchmarks/run_benchmark.py"
