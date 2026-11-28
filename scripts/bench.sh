#!/usr/bin/env bash
# Protokol benchmark: 3 run, ambil median, catat spek mesin.
# Angka tanpa spek mesin tidak sah (docs/testing.md).
set -euo pipefail

echo "== Spek mesin =="
uname -a
if command -v nproc >/dev/null; then echo "CPU cores: $(nproc)"; fi
if [ -r /proc/meminfo ]; then grep -i 'memtotal' /proc/meminfo || true; fi
echo
echo "Catat hasilmu di runs/<sesi>/metrics.json"
