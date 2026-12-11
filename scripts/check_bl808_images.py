#!/usr/bin/env python3
"""Sanity checks for the BL808 board images (C906 / E907 / E902).

Run after building the boards with the workspace aliases::

    cargo bl808-c906 --release
    cargo bl808-e907 --release
    cargo bl808-e902 --release
    python3 scripts/check_bl808_images.py

These catch mistakes that still compile and link but yield an image the core
cannot run:

* wrong architecture, e.g. a plain ``cargo build -p bl808-*`` from the workspace
  root silently builds for the default riscv32imac target;
* a missing ``_start`` (the ELF entry would not point at the boot code);
* trap entries whose address does not fit ``mtvec``: direct mode needs a 4-byte
  aligned base, CLIC mode keeps only ``mtvec[31:6]`` so it needs 64 bytes;
* the CLIC vector table not 64-byte aligned, or overlapped by the ``.data``
  load image;
* a missing or misplaced ``.fw_header`` boot header, which makes the boot ROM
  refuse the image before any code runs;
* the console RX interrupt handler missing from the image (nothing else
  acknowledges the UART interrupt, so it would re-fire forever).

Needs the ``llvm-tools-preview`` rustup component (or llvm tools on PATH).
Exit status is non-zero if any check fails.
"""

import argparse
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent

# Boot header layout (crates/boards/bl808-common/src/bootheader.rs).
BOOTHEADER_SIZE = 352
BOOTHEADER_MAGIC = 0x504E4642
FLASH_CFG_MAGIC = 0x47464346
CLK_CFG_MAGIC = 0x47464350
FLAG_CRC_IGNORE = 1 << 16
FLAG_HASH_IGNORE = 1 << 17

BOARDS = [
    {
        "name": "bl808-c906",
        "target": "riscv64imac-unknown-none-elf",
        "elf_class": "64-bit",
        "flags_required": {"EF_RISCV_RVC"},
        "flags_forbidden": {"EF_RISCV_RVE", "EF_RISCV_FLOAT_ABI_SINGLE", "EF_RISCV_FLOAT_ABI_DOUBLE"},
        # mtvec is written in direct mode: BASE must be 4-byte aligned.
        "aligned": {"bl808_trap_entry": 4},
        "vector_table": False,
        # cpu_cfg[2] = D0; header sits in the 4 KiB below the XIP base.
        "cpu_index": 2,
        "header_vma": 0x57FFF000,
    },
    {
        "name": "bl808-e907",
        "target": "riscv32imafc-unknown-none-elf",
        "elf_class": "32-bit",
        "flags_required": {"EF_RISCV_RVC", "EF_RISCV_FLOAT_ABI_SINGLE"},
        "flags_forbidden": {"EF_RISCV_RVE"},
        # CLIC mode: mtvec[31:6] is the BASE; mtvt table is 64-byte aligned.
        "aligned": {"bl808_default_trap": 64, "BL808_VECTORS": 64},
        "vector_table": True,
        # cpu_cfg[1] = LP; LP images live at 0x58020000, so the header is below it.
        "cpu_index": 1,
        "header_vma": 0x5801F000,
    },
    {
        "name": "bl808-e902",
        "target": "riscv32emc-unknown-none-elf",
        "elf_class": "32-bit",
        "flags_required": {"EF_RISCV_RVC", "EF_RISCV_RVE"},
        "flags_forbidden": {"EF_RISCV_FLOAT_ABI_SINGLE", "EF_RISCV_FLOAT_ABI_DOUBLE"},
        "aligned": {"bl808_default_trap": 64, "BL808_VECTORS": 64},
        "vector_table": True,
        # cpu_cfg[0] = M0.
        "cpu_index": 0,
        "header_vma": 0x57FFF000,
    },
]

# Every board registers this function for the console IRQ; it is only
# referenced through a function pointer, so it stays in the image only if the
# registration is still there.
CONSOLE_IRQ_HANDLER = "console_irq_handler"


def llvm_tool(name):
    """Finds an LLVM tool: rustup's llvm-tools component first, then PATH."""
    try:
        sysroot = subprocess.check_output(
            ["rustc", "--print", "sysroot"], text=True, cwd=REPO
        ).strip()
        verbose = subprocess.check_output(["rustc", "-vV"], text=True, cwd=REPO)
        host = re.search(r"^host: (\S+)", verbose, re.M).group(1)
        candidate = Path(sysroot) / "lib" / "rustlib" / host / "bin" / name
        if candidate.exists():
            return str(candidate)
    except (OSError, subprocess.CalledProcessError, AttributeError):
        pass
    found = shutil.which(name)
    if found:
        return found
    sys.exit(f"error: {name} not found (install the llvm-tools-preview rustup component)")


def run(*cmd):
    return subprocess.check_output([str(c) for c in cmd], text=True)


def read_section_bytes(objcopy, elf, name):
    """Returns the raw bytes of an ELF section, or None when it is absent."""
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "section.bin"
        try:
            subprocess.check_call(
                [str(objcopy), "-O", "binary", "--only-section", name, str(elf), str(out)],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
        except (OSError, subprocess.CalledProcessError):
            return None
        if not out.is_file():
            return None
        return out.read_bytes()


def read_header(readobj, elf):
    out = run(readobj, "-h", elf)
    return {
        "class": re.search(r"Class:\s*(\S+)", out).group(1),
        "machine": re.search(r"Machine:\s*(\S+)", out).group(1),
        "entry": int(re.search(r"Entry:\s*(0x[0-9A-Fa-f]+)", out).group(1), 16),
        "flags": set(re.findall(r"\b(EF_RISCV_\w+)\b", out)),
    }


def read_symbols(nm, elf):
    symbols = {}
    for line in run(nm, "--defined-only", elf).splitlines():
        parts = line.split()
        if len(parts) == 3:
            symbols[parts[2]] = int(parts[0], 16)
    return symbols


def read_section(objdump, elf, name):
    """Returns (vma, size) of an output section, or None."""
    columns = None
    for line in run(objdump, "-h", elf).splitlines():
        parts = line.split()
        if parts[:1] == ["Idx"]:
            columns = {title: index for index, title in enumerate(parts)}
        elif columns and len(parts) > columns["VMA"] and parts[1] == name:
            return int(parts[columns["VMA"]], 16), int(parts[columns["Size"]], 16)
    return None


def check_boot_header(board, elf, tools):
    """Checks the `.fw_header` section the boot ROM needs before loading.

    A missing or misplaced header links fine but produces an image the boot ROM
    silently refuses, so it is gated here.
    """
    results = []

    def record(ok, description):
        results.append((ok, description))

    section = read_section(tools["objdump"], elf, ".fw_header")
    if section is None:
        record(False, ".fw_header section is present")
        return results
    vma, size = section
    record(True, f".fw_header section is present (0x{size:x} bytes @ 0x{vma:x})")

    record(size == BOOTHEADER_SIZE,
           f".fw_header is {BOOTHEADER_SIZE} bytes (got 0x{size:x})")
    record(vma == board["header_vma"],
           f".fw_header is at 0x{board['header_vma']:x} (got 0x{vma:x})")

    header = read_section_bytes(tools["objcopy"], elf, ".fw_header")
    if header is None or len(header) < BOOTHEADER_SIZE:
        record(False, ".fw_header contents are readable")
        return results

    magic, = struct.unpack_from("<I", header, 0)
    record(magic == BOOTHEADER_MAGIC,
           f"header magic is 0x{BOOTHEADER_MAGIC:08x} (got 0x{magic:08x})")

    flash_magic, = struct.unpack_from("<I", header, 8)
    record(flash_magic == FLASH_CFG_MAGIC,
           f"flash cfg magic is 0x{FLASH_CFG_MAGIC:08x} (got 0x{flash_magic:08x})")

    clk_magic, = struct.unpack_from("<I", header, 100)
    record(clk_magic == CLK_CFG_MAGIC,
           f"clock cfg magic is 0x{CLK_CFG_MAGIC:08x} (got 0x{clk_magic:08x})")

    flags, = struct.unpack_from("<I", header, 128)
    record(bool(flags & FLAG_CRC_IGNORE), "basic_cfg.crc_ignore is set")
    record(bool(flags & FLAG_HASH_IGNORE), "basic_cfg.hash_ignore is set")

    enabled = [index for index in range(3) if header[176 + index * 24] == 1]
    record(enabled == [board["cpu_index"]],
           f"exactly cpu_cfg[{board['cpu_index']}] is enabled (got {enabled})")

    return results


def check_board(board, target_dir, profile, tools):
    """Returns a list of (ok, description) results for one board."""
    results = []

    def record(ok, description):
        results.append((ok, description))

    elf = target_dir / board["target"] / profile / board["name"]
    if not elf.is_file():
        record(False, f"image exists: {elf}")
        return results
    record(True, f"image exists: {elf}")

    header = read_header(tools["readobj"], elf)
    record(header["machine"] == "EM_RISCV", f"machine is EM_RISCV (got {header['machine']})")
    record(
        header["class"] == board["elf_class"],
        f"ELF class is {board['elf_class']} (got {header['class']})",
    )
    missing = board["flags_required"] - header["flags"]
    present = board["flags_forbidden"] & header["flags"]
    record(not missing, f"ELF flags include {sorted(board['flags_required'])}"
           + (f" (missing {sorted(missing)})" if missing else ""))
    record(not present, f"ELF flags exclude {sorted(board['flags_forbidden'])}"
           + (f" (found {sorted(present)})" if present else ""))

    symbols = read_symbols(tools["nm"], elf)
    start = symbols.get("_start")
    record(start is not None, "_start is defined")
    if start is not None:
        record(header["entry"] == start,
               f"ELF entry 0x{header['entry']:x} == _start 0x{start:x}")

    for symbol, alignment in board["aligned"].items():
        address = symbols.get(symbol)
        if address is None:
            record(False, f"{symbol} is defined")
        else:
            record(address % alignment == 0,
                   f"{symbol} @ 0x{address:x} is {alignment}-byte aligned")

    if board["vector_table"]:
        vector = read_section(tools["objdump"], elf, ".vector")
        sidata = symbols.get("_sidata")
        if vector is None or sidata is None:
            record(False, ".vector section and _sidata are present")
        else:
            vma, size = vector
            record(sidata >= vma + size,
                   f".data load image (_sidata 0x{sidata:x}) starts after .vector end 0x{vma + size:x}")

    results.extend(check_boot_header(board, elf, tools))

    record(any(CONSOLE_IRQ_HANDLER in name for name in symbols),
           f"console IRQ handler ({CONSOLE_IRQ_HANDLER}) is linked in")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument(
        "--target-dir",
        default=os.environ.get("CARGO_TARGET_DIR", REPO / "target"),
        help="cargo target directory (default: $CARGO_TARGET_DIR or <repo>/target)",
    )
    parser.add_argument("--profile", default="release", help="cargo profile directory")
    args = parser.parse_args()
    target_dir = Path(args.target_dir)

    tools = {
        "nm": llvm_tool("llvm-nm"),
        "objdump": llvm_tool("llvm-objdump"),
        "objcopy": llvm_tool("llvm-objcopy"),
        "readobj": llvm_tool("llvm-readobj"),
    }

    failures = 0
    for board in BOARDS:
        print(f"== {board['name']} ({board['target']})")
        for ok, description in check_board(board, target_dir, args.profile, tools):
            print(f"  {'ok  ' if ok else 'FAIL'} {description}")
            failures += not ok

    if failures:
        print(f"\n{failures} check(s) failed", file=sys.stderr)
        return 1
    print("\nall BL808 image checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
