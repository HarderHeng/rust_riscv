#!/usr/bin/env python3
"""Turn a BL808 board ELF into a flash image the boot ROM will load.

The BL808 boot ROM expects the image to start with a 352-byte boot header
followed by the image body at a 4 KiB offset. This script extracts the loadable
segments from the linked ELF, patches the header fields the boot ROM checks, and
writes a single flat binary:

* ``basic_cfg.img_len_cnt`` (offset 140) - image body length
* ``flash_cfg.crc32`` (offset 96) - CRC-32 over bytes 12..96
* ``clk_cfg.crc32`` (offset 124) - CRC-32 over bytes 104..124
* ``bootheader.crc32`` (offset 348) - CRC-32 over bytes 0..348

The CRC ranges and the length encoding were verified against the Bouffalo SDK
image post-processing tool (``bflb_fw_post_proc``): it rewrites exactly these
four fields and leaves the rest of the header untouched.

Segments are placed by **load address** (LMA), which is what the boot ROM
copies. Segments with ``filesz == 0`` (``.bss``, ``.stack``) carry no flash
contents and are skipped. The header and the body are separated by the 4 KiB
``group_image_offset`` the header declares.

Usage::

    python3 scripts/bl808_pack_image.py <elf> <output.bin> [--verify]

``--verify`` re-reads the produced image and checks every CRC plus the recorded
length, so a corrupted pack fails here instead of on hardware.
"""

import argparse
import struct
import sys
import zlib
from pathlib import Path

# Boot header layout (see crates/boards/bl808-common/src/bootheader.rs).
HEADER_SIZE = 352
FW_LENGTH_OFFSET = 140
FW_HASH_OFFSET = 144
FLASH_CFG_CRC_OFFSET = 96
FLASH_CFG_CRC_RANGE = (12, 96)
CLK_CFG_CRC_OFFSET = 124
CLK_CFG_CRC_RANGE = (104, 124)
HEADER_CRC_OFFSET = 348
GROUP_IMAGE_OFFSET_POS = 132

BOOTHEADER_MAGIC = 0x504E4642
FLASH_CFG_MAGIC = 0x47464346
CLK_CFG_MAGIC = 0x47464350

# `basic_cfg` flags written by `basic_cfg_bits()` in the Rust header.
FLAG_CRC_IGNORE = 1 << 16
FLAG_HASH_IGNORE = 1 << 17

PT_LOAD = 1


class PackError(Exception):
    """Raised when the ELF or the resulting image is not usable."""


def read_load_segments(elf_path: Path):
    """Returns the ELF's PT_LOAD segments as (paddr, vaddr, data) tuples."""
    raw = elf_path.read_bytes()
    if raw[:4] != b"\x7fELF":
        raise PackError(f"{elf_path} is not an ELF file")

    is_64 = raw[4] == 2
    endian = "<" if raw[5] == 1 else ">"

    if is_64:
        e_phoff, = struct.unpack_from(endian + "Q", raw, 0x20)
        e_phentsize, e_phnum = struct.unpack_from(endian + "HH", raw, 0x36)
        fmt = endian + "IIQQQQQQ"
        # field order: type, flags, offset, vaddr, paddr, filesz, memsz, align
        idx = dict(p_type=0, p_offset=2, p_vaddr=3, p_paddr=4, p_filesz=5)
    else:
        e_phoff, = struct.unpack_from(endian + "I", raw, 0x1C)
        e_phentsize, e_phnum = struct.unpack_from(endian + "HH", raw, 0x2A)
        fmt = endian + "IIIIIIII"
        # field order: type, offset, vaddr, paddr, filesz, memsz, flags, align
        idx = dict(p_type=0, p_offset=1, p_vaddr=2, p_paddr=3, p_filesz=4)

    if e_phoff == 0 or e_phnum == 0:
        raise PackError(f"{elf_path} has no program headers; link it with the board linker script")

    segments = []
    for index in range(e_phnum):
        values = struct.unpack_from(fmt, raw, e_phoff + index * e_phentsize)
        if values[idx["p_type"]] != PT_LOAD:
            continue
        filesz = values[idx["p_filesz"]]
        offset = values[idx["p_offset"]]
        segments.append((
            values[idx["p_paddr"]],
            values[idx["p_vaddr"]],
            raw[offset:offset + filesz],
        ))

    if not segments:
        raise PackError(f"{elf_path} has no loadable segments")
    return segments


def crc32(data: bytes) -> int:
    return zlib.crc32(data) & 0xFFFFFFFF


def patch_header(header: bytearray, body_len: int) -> None:
    """Fills in the fields the boot ROM verifies."""
    struct.pack_into("<I", header, FW_LENGTH_OFFSET, body_len & 0xFFFFFFFF)

    start, end = FLASH_CFG_CRC_RANGE
    struct.pack_into("<I", header, FLASH_CFG_CRC_OFFSET, crc32(bytes(header[start:end])))

    start, end = CLK_CFG_CRC_RANGE
    struct.pack_into("<I", header, CLK_CFG_CRC_OFFSET, crc32(bytes(header[start:end])))

    # The header CRC covers everything before itself, so it must be written last.
    struct.pack_into("<I", header, HEADER_CRC_OFFSET, crc32(bytes(header[:HEADER_CRC_OFFSET])))


def verify_image(image: bytes) -> list:
    """Returns a list of (ok, description) checks for a packed image."""
    results = []

    def record(ok, description):
        results.append((ok, description))

    if len(image) < HEADER_SIZE:
        record(False, f"image is at least {HEADER_SIZE} bytes (got {len(image)})")
        return results
    record(True, f"image is at least {HEADER_SIZE} bytes (got {len(image)})")

    header = image[:HEADER_SIZE]

    magic, = struct.unpack_from("<I", header, 0)
    record(magic == BOOTHEADER_MAGIC,
           f"magic is 0x{BOOTHEADER_MAGIC:08x} (got 0x{magic:08x})")

    flash_magic, = struct.unpack_from("<I", header, 8)
    record(flash_magic == FLASH_CFG_MAGIC,
           f"flash cfg magic is 0x{FLASH_CFG_MAGIC:08x} (got 0x{flash_magic:08x})")

    clk_magic, = struct.unpack_from("<I", header, 100)
    record(clk_magic == CLK_CFG_MAGIC,
           f"clock cfg magic is 0x{CLK_CFG_MAGIC:08x} (got 0x{clk_magic:08x})")

    start, end = FLASH_CFG_CRC_RANGE
    stored, = struct.unpack_from("<I", header, FLASH_CFG_CRC_OFFSET)
    computed = crc32(header[start:end])
    record(stored == computed,
           f"flash cfg CRC is 0x{computed:08x} (got 0x{stored:08x})")

    start, end = CLK_CFG_CRC_RANGE
    stored, = struct.unpack_from("<I", header, CLK_CFG_CRC_OFFSET)
    computed = crc32(header[start:end])
    record(stored == computed,
           f"clock cfg CRC is 0x{computed:08x} (got 0x{stored:08x})")

    stored, = struct.unpack_from("<I", header, HEADER_CRC_OFFSET)
    computed = crc32(header[:HEADER_CRC_OFFSET])
    record(stored == computed,
           f"header CRC is 0x{computed:08x} (got 0x{stored:08x})")

    group_offset, = struct.unpack_from("<I", header, GROUP_IMAGE_OFFSET_POS)
    body = image[group_offset:]
    length, = struct.unpack_from("<I", header, FW_LENGTH_OFFSET)
    record(length == len(body),
           f"img_len_cnt is {len(body)} (got {length})")

    flags, = struct.unpack_from("<I", header, 128)
    record(bool(flags & FLAG_CRC_IGNORE), "basic_cfg.crc_ignore is set")
    record(bool(flags & FLAG_HASH_IGNORE), "basic_cfg.hash_ignore is set")

    return results


def pack(elf_path: Path, output_path: Path) -> bytes:
    segments = read_load_segments(elf_path)

    # The header segment is the one whose load address sits below the image
    # body; identify it by size so a board cannot accidentally pack two.
    header_segments = [s for s in segments if len(s[2]) == HEADER_SIZE]
    if not header_segments:
        raise PackError(
            f"{elf_path} has no {HEADER_SIZE}-byte load segment; the boot ROM "
            "would refuse this image. Check the board's linker.ld and "
            "src/fw_header.rs."
        )
    if len(header_segments) > 1:
        raise PackError(f"{elf_path} has {len(header_segments)} header-sized segments; expected one")

    header_addr, _header_vaddr, header_data = header_segments[0]

    body_segments = [s for s in segments if s is not header_segments[0] and s[2]]
    if not body_segments:
        raise PackError(f"{elf_path} has no loadable body segments")

    body_segments.sort(key=lambda s: s[0])

    # The boot ROM copies the body as one block, so segments must be laid out in
    # ascending order. Linker alignment padding between segments is normal and
    # is filled with 0xff, but a large gap would mean the linker placed
    # something the boot ROM cannot reach.
    max_gap = 0x1000
    for (prev_addr, _pv, prev_data), (addr, _v, _data) in zip(body_segments, body_segments[1:]):
        gap_bytes = addr - (prev_addr + len(prev_data))
        if gap_bytes < 0:
            raise PackError(
                f"body segments 0x{prev_addr:08x}+{len(prev_data)} and 0x{addr:08x} overlap"
            )
        if gap_bytes > max_gap:
            raise PackError(
                f"body segments 0x{prev_addr:08x}+{len(prev_data)} and 0x{addr:08x} "
                f"are 0x{gap_bytes:x} apart; that exceeds the 0x{max_gap:x} padding "
                "the boot ROM can bridge"
            )

    body_start = body_segments[0][0]
    body_end = body_segments[-1][0] + len(body_segments[-1][2])
    header = bytearray(header_data)
    declared_offset, = struct.unpack_from("<I", header, GROUP_IMAGE_OFFSET_POS)
    gap = body_start - header_addr
    if gap != declared_offset:
        raise PackError(
            f"header declares group_image_offset 0x{declared_offset:x} but the "
            f"body starts 0x{gap:x} after the header; the linker script and the "
            "header disagree"
        )

    # Lay the body out by load address, filling alignment padding with 0xff.
    body = bytearray(b"\xff" * (body_end - body_start))
    for addr, _vaddr, data in body_segments:
        start = addr - body_start
        body[start:start + len(data)] = data

    # The boot ROM moves the body in 32-bit words, and the SDK post-processing
    # tool rounds the recorded length up to a 4-byte boundary. Match that so
    # the image length the header declares covers whole words.
    padding = (-len(body)) % 4
    if padding:
        body.extend(b"\x00" * padding)
    body = bytes(body)

    patch_header(header, len(body))

    image = bytes(header) + b"\xff" * (gap - HEADER_SIZE) + body
    output_path.write_bytes(image)

    print(f"packed {elf_path} -> {output_path}")
    print(f"  header  : {HEADER_SIZE} bytes @ 0x{header_addr:08x}")
    print(f"  gap     : {gap - HEADER_SIZE} bytes of 0xff")
    print(f"  body    : {len(body)} bytes @ 0x{body_start:08x} (4-byte aligned)")
    print(f"  image   : {len(image)} bytes")
    print(f"  header CRC : 0x{struct.unpack_from('<I', header, HEADER_CRC_OFFSET)[0]:08x}")
    return image


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("elf", help="linked board ELF")
    parser.add_argument("output", help="output flash image")
    parser.add_argument("--verify", action="store_true",
                        help="re-read the image and check CRCs and length")
    args = parser.parse_args()

    elf_path = Path(args.elf)
    output_path = Path(args.output)

    if not elf_path.is_file():
        print(f"error: ELF does not exist: {elf_path}", file=sys.stderr)
        return 1

    try:
        pack(elf_path, output_path)
    except PackError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1

    if args.verify:
        results = verify_image(output_path.read_bytes())
        print("\nverification:")
        failures = 0
        for ok, description in results:
            print(f"  {'ok  ' if ok else 'FAIL'} {description}")
            if not ok:
                failures += 1
        if failures:
            print(f"\n{failures} check(s) failed", file=sys.stderr)
            return 1
        print("\nimage verification passed")

    return 0


if __name__ == "__main__":
    sys.exit(main())
