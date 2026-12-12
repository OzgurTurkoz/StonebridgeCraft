#!/usr/bin/env bash
set -euo pipefail

if [[ -n "${BASH_SOURCE[0]:-}" && -f "${BASH_SOURCE[0]}" ]]; then
    ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
else
    ROOT_DIR="$(pwd)"
fi
cd "$ROOT_DIR"

FAIL=0

check_zero_matches() {
    local label="$1"
    local output="$2"
    if [[ -n "$output" ]]; then
        echo "[FAIL] $label"
        echo "$output"
        FAIL=1
    else
        echo "[PASS] $label"
    fi
}

check_max_lines() {
    local file="$1"
    local max="$2"
    local count
    count=$(wc -l < "$file" | tr -d ' ')
    if (( count > max )); then
        echo "[FAIL] $file has $count lines (limit: $max)"
        FAIL=1
    else
        echo "[PASS] $file ($count <= $max lines)"
    fi
}

echo "=== StonebridgeCraft Anti-Spaghetti Architecture Guard ==="

# 1. Rust pure DAG: dynamically discover all domain modules in engine/*.rs (excluding mod|helpers|proxy|types|tests)
DOMAIN_LIST=$(find rust/kastamonushop-ffi/src/engine -maxdepth 1 -name '*.rs' -exec basename {} .rs \; \
    | grep -Ev '^(mod|helpers|proxy|types|tests)$' | sort | paste -sd '|' -)

RUST_DOMAIN_IMPORTS=$(grep -En "use super::(${DOMAIN_LIST})\b" \
    rust/kastamonushop-ffi/src/engine/*.rs 2>/dev/null | grep -v 'engine/mod.rs:' || true)
check_zero_matches "Rust DAG: 0 cross-domain imports in engine/*.rs (${DOMAIN_LIST})" "$RUST_DOMAIN_IMPORTS"

RUST_SWALLOWED_FILTERS=$(grep -En 'let _ = execute_filter_cmd_with_target\b' \
    rust/kastamonushop-ffi/src/engine/*.rs 2>/dev/null || true)
check_zero_matches "Rust error propagation: 0 'let _ = execute_filter_cmd_with_target' in engine/*.rs" "$RUST_SWALLOWED_FILTERS"

# Production Rust panic/unwrap/expect/todo guard (excludes engine/tests/)
RUST_PANICS=$(grep -En '\.unwrap\(|\.expect\(|panic!\(|todo!\(' \
    rust/kastamonushop-ffi/src/engine/*.rs 2>/dev/null || true)
check_zero_matches "Rust safety: 0 unwrap/expect/panic!/todo! in production engine/*.rs" "$RUST_PANICS"

# 2. Kotlin ViewModel encapsulation: 0 wildcard imports, 0 @OptIn leaks, 0 unguarded internal fields
VM_WILDCARDS=$(grep -rn 'import com\.kastamonushop\.app\.viewmodel\.\*' \
    android/app/src/main/java/ 2>/dev/null || true)
check_zero_matches "Kotlin encapsulation: 0 viewmodel.* wildcard imports" "$VM_WILDCARDS"

VM_OPTIN_LEAKS=$(grep -rn 'InternalEditorVmApi' \
    android/app/src/main/java/ 2>/dev/null | grep -v '/viewmodel/' || true)
check_zero_matches "Kotlin encapsulation: 0 @InternalEditorVmApi references outside viewmodel/" "$VM_OPTIN_LEAKS"

VM_UNGUARDED_FIELDS=$(python3 - << 'PY'
import re, pathlib
p = pathlib.Path("android/app/src/main/java/com/kastamonushop/app/viewmodel/EditorViewModel.kt")
lines = p.read_text().splitlines()
hits = []
for i, line in enumerate(lines):
    if re.search(r'\binternal\s+(?:var|val)\b', line):
        prev = lines[i - 1] if i > 0 else ""
        if "@InternalEditorVmApi" not in line and "@InternalEditorVmApi" not in prev:
            hits.append(f"{p}:{i+1}: {line.strip()}")
print("\n".join(hits))
PY
)
check_zero_matches "Kotlin encapsulation: 0 unguarded internal var/val in EditorViewModel.kt" "$VM_UNGUARDED_FIELDS"

# 2b. Zero wildcard imports & <=150-line @Composable ceiling in FilterGalleryPanel.kt
FG_WILDCARDS=$(grep -En '^import .*\.\*$' \
    android/app/src/main/java/com/kastamonushop/app/FilterGalleryPanel.kt 2>/dev/null || true)
check_zero_matches "Kotlin imports: 0 wildcard imports in FilterGalleryPanel.kt" "$FG_WILDCARDS"

FG_LONG_COMPOSABLES=$(python3 - << 'PY'
import re, pathlib
p = pathlib.Path("android/app/src/main/java/com/kastamonushop/app/FilterGalleryPanel.kt")
lines = p.read_text().splitlines()
hits = []
i = 0
while i < len(lines):
    if lines[i].strip() == "@Composable":
        start = i
        j = i + 1
        while j < len(lines) and "fun " not in lines[j]:
            j += 1
        fn_name = re.search(r'fun\s+(\w+)', lines[j]).group(1) if j < len(lines) and re.search(r'fun\s+(\w+)', lines[j]) else "unknown"
        depth = 0
        opened = False
        k = j
        while k < len(lines):
            for ch in lines[k]:
                if ch == '{':
                    depth += 1
                    opened = True
                elif ch == '}':
                    depth -= 1
            if opened and depth == 0:
                break
            k += 1
        length = k - start + 1
        if length > 150:
            hits.append(f"{p}:{start+1} {fn_name} ({length} lines > 150)")
        i = k + 1
    else:
        i += 1
print("\n".join(hits))
PY
)
check_zero_matches "Compose modularity: all @Composable functions <= 150 lines in FilterGalleryPanel.kt" "$FG_LONG_COMPOSABLES"

# 3. Compose routers: 0 Boolean-returning @Composable functions in BottomPanels*.kt & StudioBottomPanelHost.kt
BOOL_ROUTERS=$(python3 - << 'PY'
import re, pathlib
base = pathlib.Path("android/app/src/main/java/com/kastamonushop/app")
files = sorted(base.glob("BottomPanels*.kt")) + [base / "StudioBottomPanelHost.kt"]
hits = []
pat = re.compile(r'@Composable\s+(?:internal\s+|private\s+|public\s+)?fun\s+\w+\s*\([^)]*\)\s*:\s*Boolean', re.S)
for f in files:
    if f.exists():
        txt = f.read_text()
        for m in pat.finditer(txt):
            line = txt[:m.start()].count("\n") + 1
            hits.append(f"{f}:{line}")
print("\n".join(hits))
PY
)
check_zero_matches "Compose routers: 0 Boolean-returning @Composable in BottomPanels*/StudioBottomPanelHost" "$BOOL_ROUTERS"

# 4. Zero legacy Parca*.kt files anywhere under android/app/src/main/java/
PARCA_FILES=$(find android/app/src/main/java -name 'Parca*.kt' 2>/dev/null || true)
check_zero_matches "File naming: 0 legacy Parca*.kt files in android/app/src/main/java/" "$PARCA_FILES"

# 5. Anti-monolith line ceilings (+ monitoring [WARN] for 3200+ line Rust engine modules)
check_max_lines "android/app/src/main/java/com/kastamonushop/app/StudioScreen.kt" 1650
check_max_lines "android/app/src/main/java/com/kastamonushop/app/StudioBottomPanelHost.kt" 450
check_max_lines "android/app/src/main/java/com/kastamonushop/app/viewmodel/EditorViewModel.kt" 1000
for rs in rust/kastamonushop-ffi/src/engine/*.rs; do
    check_max_lines "$rs" 3500
    rs_lines=$(wc -l < "$rs" | tr -d ' ')
    if (( rs_lines >= 3200 && rs_lines <= 3500 )); then
        echo "[WARN] $rs is approaching monolith ceiling ($rs_lines >= 3200 lines)"
    fi
done

if (( FAIL != 0 )); then
    echo "=== Architecture Guard FAILED ==="
    exit 1
fi
echo "=== Architecture Guard PASSED (100% clean) ==="
