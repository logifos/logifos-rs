#!/usr/bin/env python3
"""
Extract benchmark results from cargo bench output.
Generates a JSON file with timing data for the dashboard.
"""

import re
import json
import sys
from pathlib import Path

def extract_benchmarks(input_file: str, output_file: str) -> None:
    """Extract benchmark results from cargo bench output."""
    with open(input_file, 'r') as f:
        output = f.read()

    # Parse criterion's estimates: the benchmark id, then the typical
    # sequence "time: [lower estimate upper]" with a unit per value.
    criterion = re.findall(
        r'^([A-Za-z0-9_./-]+)\s+time:\s+\[\s*'
        r'([0-9.]+)\s*(ns|\u00b5s|\u03bcs|ms|s)\s+'
        r'([0-9.]+)\s*(ns|\u00b5s|\u03bcs|ms|s)\s+'
        r'([0-9.]+)\s*(ns|\u00b5s|\u03bcs|ms|s)\s*\]',
        output,
        re.MULTILINE,
    )
    scale = {'ns': 1.0, '\u00b5s': 1e3, '\u03bcs': 1e3, 'ms': 1e6, 's': 1e9}

    # Parse libtest bench results, for a target still on the built-in harness.
    # Format: "test bench_name ... bench: 1,234 ns/iter (+/- 56)"
    pattern = r'test\s+(\S+)\s+.*bench:\s+([0-9,]+)\s+ns/iter\s+\(\+/-\s+([0-9,]+)\)'
    matches = re.findall(pattern, output)

    results = []
    for name, low, low_unit, typical, typical_unit, high, high_unit in criterion:
        time = float(typical) * scale[typical_unit]
        # The criterion estimate's spread, as the dashboard's +/- column.
        var = max(float(high) * scale[high_unit], float(low) * scale[low_unit]) - time
        results.append({
            'name': name,
            'time_ns': time,
            'variance_ns': var,
            'time_us': time / 1000,
            'time_ms': time / 1_000_000,
        })
    for name, time_ns, variance in matches:
        time = int(time_ns.replace(',', ''))
        var = int(variance.replace(',', ''))
        results.append({
            'name': name,
            'time_ns': time,
            'variance_ns': var,
            'time_us': time / 1000,
            'time_ms': time / 1_000_000,
        })

    # Sort by time
    results.sort(key=lambda x: x['time_ns'])

    # Save as JSON
    Path(output_file).parent.mkdir(parents=True, exist_ok=True)
    with open(output_file, 'w') as f:
        json.dump(results, f, indent=2)

    print(f"Extracted {len(results)} benchmark results")
    for r in results:
        print(f"  {r['name']}: {r['time_ns']} ns")

if __name__ == '__main__':
    if len(sys.argv) != 3:
        print("Usage: extract_benchmarks.py <input_file> <output_file>")
        sys.exit(1)

    extract_benchmarks(sys.argv[1], sys.argv[2])
