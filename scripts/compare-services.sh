#!/usr/bin/env bash
# Fixed current compositor/shell/toolchain and identical disposable fixtures;
# only the eight-process set's service implementations change. Reference comes
# from the merged commit rather than mutable files in the working directory.
set -euo pipefail
cd "$(dirname "$0")/.."
out=${AURORA_COMPARE_DIR:?Set an evidence directory}; mkdir -p "$out"; out=$(realpath "$out")
for variant in reference candidate; do
  AURORA_SOAK_RESULT="$out/$variant.json" scripts/soak-desktop-integration.sh "$variant"
done
python3 - "$out" <<'PY'
import json,sys
from pathlib import Path
r,c=[json.loads((Path(sys.argv[1])/f'{v}.json').read_text()) for v in ('reference','candidate')]
assert r['environment']==c['environment'] and r['kernel']==c['kernel'] and r['processes'].keys()==c['processes'].keys()
for field in ['sampled_total_pss_kib','sampled_total_cpu_percent','notify_median_ms','notify_p95_ms','read_median_ms','read_p95_ms','compositor_to_control_ms','first_desktop_frame_ms']:
    print(f'::notice::Controlled service comparison {field}: reference={r[field]:.3f} candidate={c[field]:.3f}')
PY
