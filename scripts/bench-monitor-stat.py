#!/usr/bin/env python3
"""Isolate Linux stat parser cost; not GTK CPU or a desktop soak.

Usage: python3 scripts/bench-monitor-stat.py <baseline commit> <candidate commit>
Compiles the parser from both revisions together with the same rustc and inputs.
"""

import json
import math
from pathlib import Path
from statistics import median
import subprocess as sp
import sys
import tempfile

source = "crates/aurora-system-monitor/src/sample.rs"
refs = [
    sp.check_output(
        ["git", "rev-parse", "--verify", r + "^{commit}"], text=True
    ).strip()
    for r in sys.argv[1:]
]
if len(refs) != 2:
    sys.exit(__doc__)
modules = []
for label, ref in zip(("baseline", "candidate"), refs):
    src = sp.check_output(["git", "show", f"{ref}:{source}"], text=True)
    parser = src[src.index("#[derive(") : src.index("fn process(")]
    modules.append(f"""mod {label} {{ {parser}
    pub fn run(line: &str) -> u128 {{ let start=std::time::Instant::now();
        for _ in 0..100000 {{std::hint::black_box(parse(std::hint::black_box(line),1234,1000,4096).unwrap());}}
        start.elapsed().as_nanos()
    }} }}""")
main = """fn main(){let line=format!("1234 (monitor ) test) S {}",(1..50).map(|i|i.to_string()).collect::<Vec<_>>().join(" "));
for i in 0..26 {let (a,b)=if i%2==0{(baseline::run(&line),candidate::run(&line))}else{let b=candidate::run(&line);(baseline::run(&line),b)};
if i>0{println!("{a} {b}")}}}"""
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    (root / "bench.rs").write_text("\n".join(modules + [main]))
    sp.run(
        ["rustc", "--edition=2021", "-O", "-Adead_code", "bench.rs"],
        cwd=root,
        check=True,
    )
    times = [
        [int(v) / 100000 for v in line.split()]
        for line in sp.check_output([root / "bench"], text=True).splitlines()
    ]
result = {
    "kind": "synthetic single proc/stat parse; no I/O, GTK or GPU",
    "rustc": sp.check_output(["rustc", "--version"], text=True).strip(),
    "iterations_per_pair": 100000,
    "pairs": len(times),
}
for i, label in enumerate(("baseline", "candidate")):
    samples = sorted(row[i] for row in times)
    result[label] = {
        "commit": refs[i],
        "median_ns": round(median(samples), 2),
        "p95_ns": round(samples[math.ceil(len(samples) * 0.95) - 1], 2),
    }
print(json.dumps(result, indent=2))
