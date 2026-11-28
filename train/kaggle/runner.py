"""Kerangka runner sesi Kaggle untuk Jeumpa.

Fase 0: hanya placeholder. Sesi GPU nyata dimulai Fase 4.
Jalankan dengan: python train/kaggle/runner.py --help
"""

import argparse
import json
import os


def main():
    parser = argparse.ArgumentParser(description="Jeumpa Kaggle runner (skeleton)")
    parser.add_argument("--session", default="000-baseline")
    parser.add_argument("--dry-run", action="store_true")
    args = parser.parse_args()

    print(json.dumps({"session": args.session, "dry_run": args.dry_run, "status": "skeleton"}, indent=2))


if __name__ == "__main__":
    main()
