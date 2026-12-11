#!/usr/bin/env bash
# Start an OpenOCD GDB server for one BL808 core.
#
# JTAG provides debug access; flashing is done over UART by
# scripts/bl808_flash.sh. The adapter defaults to the Bouffalo FT2232D probe;
# override with OPENOCD_INTERFACE for a different probe (for example
# `interface/ch347.cfg` for a CH347 adapter).
#
# Usage:
#   scripts/bl808_gdb.sh <board> [--interface interface/ftdi/ft2232d.cfg]
#
# Then, in another terminal:
#   riscv32-unknown-elf-gdb target/riscv32imafc-unknown-none-elf/release/bl808-e907
#   (gdb) target remote :3333
#
# This script has NOT been run against hardware: no BL808 board was attached
# when it was written.
set -euo pipefail

usage() {
    echo "usage: $0 <board> [--interface <openocd interface cfg>]" >&2
    echo "  board: bl808-e902 | bl808-e907 | bl808-c906" >&2
}

if [[ $# -lt 1 ]]; then
    usage
    exit 2
fi

BOARD="$1"
shift

INTERFACE="${OPENOCD_INTERFACE:-interface/ftdi/ft2232d.cfg}"
while [[ $# -gt 0 ]]; do
    case "$1" in
        --interface) INTERFACE="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "error: unknown argument: $1" >&2; usage; exit 2 ;;
    esac
done

case "$BOARD" in
    bl808-e902|bl808-e907|bl808-c906) ;;
    *) echo "error: unknown board: $BOARD" >&2; usage; exit 2 ;;
esac

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_CFG="$REPO_ROOT/crates/boards/$BOARD/openocd.cfg"

if [[ ! -f "$TARGET_CFG" ]]; then
    echo "error: missing OpenOCD config: $TARGET_CFG" >&2
    exit 1
fi

if ! command -v openocd >/dev/null 2>&1; then
    echo "error: openocd not found in PATH" >&2
    exit 1
fi

# The board configs source the interface themselves so that a probe can be
# swapped without editing them; strip that line when an override is given.
if [[ "$INTERFACE" != "interface/ftdi/ft2232d.cfg" ]]; then
    TMP_CFG="$(mktemp --suffix=.cfg)"
    trap 'rm -f "$TMP_CFG"' EXIT
    grep -v '^source \[find interface/' "$TARGET_CFG" > "$TMP_CFG"
    TARGET_CFG="$TMP_CFG"
fi

echo "OpenOCD GDB server for $BOARD"
echo "  interface: $INTERFACE"
echo "  target   : $TARGET_CFG"
echo "  gdb port : 3333"
echo

exec openocd -f "$INTERFACE" -f "$TARGET_CFG"
