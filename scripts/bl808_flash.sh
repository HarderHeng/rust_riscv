#!/usr/bin/env bash
# Flash a packed BL808 image through the boot ROM over UART.
#
# The BL808 boot ROM accepts a new image over UART when GPIO39 is strapped high
# at reset (see the "启动选项" table in the BL808 datasheet). OpenOCD/JTAG is
# used for debugging only, so this script drives the SDK's `BLFlashCommand`
# rather than the GDB stub.
#
# Usage:
#   scripts/bl808_flash.sh <board> <image.bin> [--port /dev/ttyUSB0]
#
#   board   one of: bl808-e902, bl808-e907, bl808-c906
#   image   output of scripts/bl808_pack_image.py
#
# Environment:
#   BLFLASH_CMD   path to the SDK's BLFlashCommand-ubuntu binary
#   BL808_PORT    serial port (default /dev/ttyUSB0)
#
# This script has NOT been run against hardware: no BL808 board was attached
# when it was written. It fails fast with a clear message rather than guessing.
set -euo pipefail

usage() {
    echo "usage: $0 <board> <image.bin> [--port /dev/ttyUSB0]" >&2
    echo "  board: bl808-e902 | bl808-e907 | bl808-c906" >&2
}

if [[ $# -lt 2 ]]; then
    usage
    exit 2
fi

BOARD="$1"
IMAGE="$2"
shift 2

PORT="${BL808_PORT:-/dev/ttyUSB0}"
while [[ $# -gt 0 ]]; do
    case "$1" in
        --port) PORT="$2"; shift 2 ;;
        -h|--help) usage; exit 0 ;;
        *) echo "error: unknown argument: $1" >&2; usage; exit 2 ;;
    esac
done

case "$BOARD" in
    bl808-e902|bl808-e907|bl808-c906) ;;
    *) echo "error: unknown board: $BOARD" >&2; usage; exit 2 ;;
esac

if [[ ! -f "$IMAGE" ]]; then
    echo "error: image does not exist: $IMAGE" >&2
    echo "       build it first: python3 scripts/bl808_pack_image.py <elf> $IMAGE" >&2
    exit 1
fi

# The boot ROM handshake runs at 500 kbaud and the payload at 2 Mbaud
# (SDK eflash_loader_cfg.conf: speed_uart_boot / speed_uart_load).
BAUDRATE="${BL808_BAUDRATE:-2000000}"

if [[ ! -e "$PORT" ]]; then
    cat >&2 <<EOF
error: serial port not found: $PORT

Flashing needs the board's UART connected and the chip in download mode:
  1. Connect the board's UART to this machine.
  2. Strap GPIO39 high, then reset the board (boot ROM enters UART download).
  3. Re-run with the right port:
       $0 $BOARD $IMAGE --port /dev/ttyUSB0
EOF
    exit 1
fi

CMD="${BLFLASH_CMD:-}"
if [[ -z "$CMD" ]]; then
    for candidate in \
        "$HOME/.local/bin/BLFlashCommand-ubuntu" \
        "/usr/local/bin/BLFlashCommand-ubuntu" \
        "BLFlashCommand-ubuntu"; do
        if command -v "$candidate" >/dev/null 2>&1; then
            CMD="$(command -v "$candidate")"
            break
        fi
    done
fi

if [[ -z "$CMD" ]]; then
    cat >&2 <<EOF
error: BLFlashCommand not found.

The BL808 is flashed through the boot ROM using Bouffalo Lab's flash tool.
Install it from the Bouffalo SDK
(tools/bflb_tools/bouffalo_flash_cube/BLFlashCommand-ubuntu) and point
BLFLASH_CMD at it:

  export BLFLASH_CMD=/path/to/BLFlashCommand-ubuntu
  $0 $BOARD $IMAGE --port $PORT
EOF
    exit 1
fi

echo "flashing $BOARD via $PORT at $BAUDRATE baud"
echo "  image: $IMAGE ($(stat -c %s "$IMAGE") bytes)"
echo "  tool : $CMD"
echo

exec "$CMD" \
    --interface uart \
    --port "$PORT" \
    --chipname bl808 \
    --baudrate "$BAUDRATE" \
    --firmware "$IMAGE"
