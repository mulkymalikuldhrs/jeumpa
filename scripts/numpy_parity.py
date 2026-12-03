#!/usr/bin/env python3
"""NumPy parity check for jeumpa-core matrix operations (Gate 0).

Runs the Rust fixture example, recomputes the same operations with NumPy,
and writes runs/000-baseline/numpy_parity.json. Exit code is non-zero when
the tolerance is violated.
"""

import json
import pathlib
import subprocess
import sys

TOLERANCE = 1e-5
ROOT = pathlib.Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "runs" / "000-baseline" / "numpy_parity.json"


def main() -> int:
    try:
        import numpy as np
    except ImportError:
        print("numpy is required: python3 -m pip install numpy", file=sys.stderr)
        return 2

    raw = subprocess.run(
        ["cargo", "run", "-q", "--example", "matmul_fixture", "-p", "jeumpa-core"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    rust = json.loads(raw)

    a = np.array(rust["a"], dtype=np.float64)
    b = np.array(rust["b"], dtype=np.float64)
    product = np.array(rust["product"], dtype=np.float64)
    transpose = np.array(rust["transpose_a"], dtype=np.float64)

    expected_product = a @ b
    expected_transpose = a.T

    matmul_diff = float(np.max(np.abs(product - expected_product)))
    transpose_diff = float(np.max(np.abs(transpose - expected_transpose)))
    passed = matmul_diff < TOLERANCE and transpose_diff < TOLERANCE

    report = {
        "check": "numpy-parity-matmul-transpose",
        "tolerance": TOLERANCE,
        "matmul_max_abs_diff": matmul_diff,
        "transpose_max_abs_diff": transpose_diff,
        "shapes": {
            "a": list(a.shape),
            "b": list(b.shape),
            "product": list(product.shape),
        },
        "numpy_version": np.__version__,
        "passed": passed,
    }
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
