#!/usr/bin/env bash
# Linker aarch64 untuk harness replay.
#
# rustc memanggil linker target ini dengan asersi erratum Cortex-A53 yang
# tidak dikenal `zig cc`; asersi itu hanya mitigasi perangkat keras dan
# tidak relevan saat biner dijalankan di qemu-user. Sisanya diteruskan apa
# adanya, termasuk `--sysroot` bila ada.
#
# Butuh `zig` di PATH (atau set ZIG=/path/ke/zig).
set -euo pipefail

args=()
for arg in "$@"; do
  [ "$arg" = "-Wl,--fix-cortex-a53-843419" ] && continue
  args+=("$arg")
done
exec "${ZIG:-zig}" cc -target aarch64-linux-gnu "${args[@]}"
