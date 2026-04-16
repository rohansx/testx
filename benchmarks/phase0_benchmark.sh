#!/usr/bin/env bash
# Phase 0 Validation Benchmark for testx
# Tests UI-TARS 1.5 7B Q4_K_M on RTX 4050 (6GB)
set -euo pipefail

MODEL_NAME="ui-tars-1.5-7b"
SCREENSHOT_DIR="$(dirname "$0")/screenshots"
RESULTS_FILE="$(dirname "$0")/results.json"

# Colors
GREEN='\033[0;32m'
RED='\033[0;31m'
YELLOW='\033[1;33m'
NC='\033[0m'

echo "========================================="
echo " testx Phase 0 Validation Benchmark"
echo "========================================="
echo ""

# Step 1: Check prerequisites
echo "[1/4] Checking prerequisites..."
command -v ollama >/dev/null 2>&1 || { echo -e "${RED}ERROR: ollama not installed${NC}"; exit 1; }
command -v nvidia-smi >/dev/null 2>&1 || { echo -e "${RED}ERROR: nvidia-smi not found${NC}"; exit 1; }

# Check if model exists
if ! ollama list 2>/dev/null | grep -q "$MODEL_NAME"; then
    echo -e "${RED}ERROR: Model '$MODEL_NAME' not found in ollama. Run setup first.${NC}"
    exit 1
fi

echo -e "${GREEN}Prerequisites OK${NC}"
echo ""

# Step 2: VRAM baseline
echo "[2/4] Recording VRAM baseline..."
echo "Before model load:"
nvidia-smi --query-gpu=memory.used,memory.free,memory.total --format=csv,noheader
VRAM_BEFORE=$(nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits | tr -d ' ')
echo ""

# Step 3: Test model loading + inference speed
echo "[3/4] Testing model load + inference speed..."

# Warm up the model with a simple text prompt
echo "Loading model into VRAM..."
START_LOAD=$(date +%s%N)
ollama run "$MODEL_NAME" "Hello, respond with just 'ready'" --verbose 2>&1 | tail -20
END_LOAD=$(date +%s%N)
LOAD_MS=$(( (END_LOAD - START_LOAD) / 1000000 ))

echo ""
echo "After model load:"
nvidia-smi --query-gpu=memory.used,memory.free,memory.total --format=csv,noheader
VRAM_AFTER=$(nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits | tr -d ' ')
VRAM_USED=$(( VRAM_AFTER - VRAM_BEFORE ))
echo -e "Model VRAM usage: ~${VRAM_USED} MiB"
echo -e "Load time: ${LOAD_MS}ms"
echo ""

# Step 4: Element detection benchmark
echo "[4/4] Running element detection benchmark..."
echo ""

PASS=0
PARTIAL=0
FAIL=0
TOTAL=0

run_test() {
    local img="$1"
    local element="$2"
    local test_name="$3"
    TOTAL=$((TOTAL + 1))

    if [ ! -f "$img" ]; then
        echo -e "  ${YELLOW}SKIP${NC} [$test_name] — screenshot not found: $img"
        return
    fi

    echo -n "  [$test_name] Finding: \"$element\"... "

    # Send screenshot + prompt to UI-TARS
    START=$(date +%s%N)
    RESPONSE=$(ollama run "$MODEL_NAME" "You are a QA testing agent. Given this screenshot, locate the element described below and return its bounding box coordinates as [x1, y1, x2, y2] normalized to 0-1000 range. Only return the coordinates, nothing else.

Element: \"$element\"" --images "$img" 2>&1)
    END=$(date +%s%N)
    ELAPSED_MS=$(( (END - START) / 1000000 ))

    echo "${ELAPSED_MS}ms"
    echo "    Response: $RESPONSE"

    # Check if response contains coordinate-like numbers
    if echo "$RESPONSE" | grep -qE '\[?\s*[0-9]+\s*,\s*[0-9]+\s*,?\s*[0-9]*\s*,?\s*[0-9]*\s*\]?'; then
        echo -e "    ${GREEN}HAS_COORDS${NC} (manual verification needed)"
    else
        echo -e "    ${RED}NO_COORDS${NC}"
    fi
    echo ""
}

# Test cases — screenshots need to be captured first
run_test "$SCREENSHOT_DIR/01_google.png" "the search bar" "Google search bar"
run_test "$SCREENSHOT_DIR/02_github_login.png" "the sign in button" "GitHub sign in"
run_test "$SCREENSHOT_DIR/03_dashboard.png" "the sidebar navigation menu" "Dashboard sidebar"
run_test "$SCREENSHOT_DIR/04_ecommerce.png" "the add to cart button" "E-commerce add to cart"
run_test "$SCREENSHOT_DIR/05_form.png" "the email input field" "Form email input"
run_test "$SCREENSHOT_DIR/06_modal.png" "the close button on the modal" "Modal close button"
run_test "$SCREENSHOT_DIR/07_dropdown.png" "the dropdown menu" "Dropdown menu"
run_test "$SCREENSHOT_DIR/08_dark_theme.png" "the main navigation bar" "Dark theme nav"
run_test "$SCREENSHOT_DIR/09_data_table.png" "the next page button" "Table pagination"
run_test "$SCREENSHOT_DIR/10_mobile.png" "the hamburger menu icon" "Mobile hamburger menu"

echo "========================================="
echo " Summary"
echo "========================================="
echo "GPU: $(nvidia-smi --query-gpu=name --format=csv,noheader)"
echo "VRAM Total: $(nvidia-smi --query-gpu=memory.total --format=csv,noheader)"
echo "VRAM Used by Model: ~${VRAM_USED} MiB"
echo "Model Load Time: ${LOAD_MS}ms"
echo "Tests Run: $TOTAL"
echo ""
echo "NOTE: Accuracy scoring requires manual review."
echo "Mark each test as PASS/PARTIAL/FAIL in results.json"
echo "Threshold to proceed: 7/10 PASS, 0 FAIL on obvious elements"
echo "========================================="
