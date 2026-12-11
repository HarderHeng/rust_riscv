#!/usr/bin/env bash
# Cargo runner for bl808-c906.
#
# `cargo run -p bl808-c906` reaches this through the board's .cargo/config.toml.
# The BL808 is flashed over UART by the boot ROM, so this runner starts a GDB
# server for debugging instead of programming the image.
#
# To flash: pack the image, then use scripts/bl808_flash.sh
#   python3 scripts/bl808_pack_image.py <elf> image.bin --verify
#   scripts/bl808_flash.sh bl808-c906 image.bin --port /dev/ttyUSB0
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
exec "$REPO_ROOT/scripts/bl808_gdb.sh" bl808-c906 "$@"
