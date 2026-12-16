#!/usr/bin/env bash
# Build each complete revision with the same toolchain and disposable fixtures.
# Run serially on one worker; process-cold, not filesystem-cache-cold.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${AURORA_COMPARE_DIR:?Set an evidence directory}; mkdir -p "$out"; out=$(realpath "$out")
for variant in baseline candidate; do
  AURORA_SOAK_RESULT="$out/$variant.json" scripts/soak-desktop-integration.sh "$variant"
done
python3 - "$out" <<'PY'
import json,subprocess,sys
from pathlib import Path
r,c=[json.loads((Path(sys.argv[1])/f'{v}.json').read_text()) for v in ('baseline','candidate')]
assert r['source_revision']=='6811d7bc0740b614ebe910f905b463eac78b5e16'
assert c['source_revision']==subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
assert r['environment']==c['environment'] and r['kernel']==c['kernel'] and r['processes'].keys()==c['processes'].keys()
for field in ['sampled_total_pss_kib','sampled_total_cpu_percent','notify_median_ms','notify_p95_ms','read_median_ms','read_p95_ms','compositor_to_control_ms','first_desktop_frame_ms']:
    print(f'::notice::Controlled service comparison {field}: baseline={r[field]:.3f} candidate={c[field]:.3f}')
PY
