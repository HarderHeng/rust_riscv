#!/usr/bin/env bash
# Start QEMU paused with its GDB stub on TCP port 1234.
set -euo pipefail

if [[ $# -ne 1 || ! -f "$1" ]]; then
    echo "usage: $0 <kernel-elf>" >&2
    exit 2
fi

kernel="$1"
if ss -ltn '( sport = :1234 )' | grep -q LISTEN; then
    echo "GDB port 1234 is already in use; stop the existing QEMU/GDB process first." >&2
    exit 1
fi

echo "Starting QEMU with GDB server"
qemu-system-riscv32 \
    -machine virt \
    -nographic \
    -monitor none \
    -serial stdio \
    -bios none \
    -kernel "$kernel" \
    -gdb tcp::1234 \
    -S &
qemu_pid=$!
trap 'kill "$qemu_pid" 2>/dev/null || true' EXIT INT TERM

# Wait until QEMU has actually bound its GDB port before releasing the
# VS Code preLaunchTask. The probe connection is immediately closed.
for _ in {1..100}; do
    if ss -ltn '( sport = :1234 )' | grep -q LISTEN; then
        echo "QEMU GDB server listening on :1234"
        wait "$qemu_pid"
        exit $?
    fi
    if ! kill -0 "$qemu_pid" 2>/dev/null; then
        wait "$qemu_pid"
        exit $?
    fi
    sleep 0.1
done

echo "Timed out waiting for QEMU GDB server on :1234" >&2
exit 1
