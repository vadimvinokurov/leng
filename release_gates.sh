#!/usr/bin/env bash
# Release gates script — template shipped by the vvv-claude-kit plugin,
# filled with leng's release checks (see the .github/workflows/release.yml
# guard for the same version rule).
#
# Run before publishing any tag:
#   bash release_gates.sh
# On success writes .release-gates/last-run.json with ok:true for HEAD;
# the release-tag-gate hook refuses `git push --tags` while this marker
# is red or stale.

set -u

GATES=(
  # Tag must line up with the versions — same rule the CI guard enforces.
  "python3 -c \"import json,re;a=json.load(open('src-tauri/tauri.conf.json'))['version'];b=re.search(r'^version\\s*=\\s*\\\"([^\\\"]+)\\\"',open('src-tauri/Cargo.toml').read(),re.M).group(1);assert a==b or False,(a,b);print('version consistent:',a)\""
  # Full backend suite.
  "cargo test --manifest-path src-tauri/Cargo.toml"
  # Strict type check + the production bundle CI builds.
  "npm run build"
)

PROJECT_DIR="$(cd "$(dirname "$0")" && pwd -P)"
cd "$PROJECT_DIR"

MARKER_DIR=".release-gates"
MARKER="$MARKER_DIR/last-run.json"
LOG="$MARKER_DIR/last-run.log"
mkdir -p "$MARKER_DIR"

sha="$(git rev-parse HEAD 2>/dev/null || echo unknown)"
now="$(date -u +%Y-%m-%dT%H:%M:%SZ)"

echo "release gates @ $sha  $now" | tee "$LOG"

if [ "${#GATES[@]}" -eq 0 ] || [ -z "${GATES[0]}" ]; then
  echo "ERROR: GATES is empty — fill in the project's release checks before use." | tee -a "$LOG"
  printf '{"sha": "%s", "started": "%s", "ok": false, "error": "GATES empty"}\n' "$sha" "$now" > "$MARKER"
  exit 1
fi

for gate in "${GATES[@]}"; do
  echo "── gate: $gate" | tee -a "$LOG"
  if ! bash -c "$gate" >>"$LOG" 2>&1; then
    echo "── FAIL: $gate  (log: $LOG)" | tee -a "$LOG"
    printf '{"sha": "%s", "started": "%s", "ok": false, "failed_gate": "%s"}\n' \
      "$sha" "$now" "$gate" > "$MARKER"
    exit 1
  fi
  echo "── OK: $gate" | tee -a "$LOG"
done

printf '{"sha": "%s", "started": "%s", "ok": true, "gates": %d}\n' \
  "$sha" "$now" "${#GATES[@]}" > "$MARKER"
echo "── all gates green; marker: $MARKER" | tee -a "$LOG"
