# BL808 E902 Board Support (riscv32emc)

## Overview

This crate provides bare-metal support for the **BL808 E902 core** - the low-power M0 RISC-V processor on the Bouffalo Lab BL808 SoC.

**Status**: PARTIAL - image header and flash/debug flow in place; not yet run on hardware

**Target**: `riscv32emc-unknown-none-elf`
- **E**: Reduced register set (16 registers instead of 32)
- **M**: Integer multiplication/division
- **C**: Compressed instructions (16-bit)

## Core Specifications

- **Architecture**: RISC-V RV32EMC
- **Purpose**: Low-power M0 core for auxiliary tasks
- **Memory**: ITCM (Instruction TCM) + DTCM (Data TCM) + shared RAM
- **Typical Use Cases**: Low-power sensor processing, wake-on-interrupt tasks

## SDK-Derived Hardware Facts

- MCU RAM: `0x2202_0000..0x2205_8000` (OCRAM + WRAM, 224 KiB)
- UART0: `0x2000_A000`, IRQ `44`, GPIO14 TX / GPIO15 RX
- UART: Bouffalo FIFO UART (not 16550A), XCLK-based 2,000,000 baud 8N1
- CLIC: `0xE080_0000`; SDK M0 external IRQ entries use 16-79

The remaining platform work is the SDK image header/XIP linker integration,
clock/TCM startup and a CLIC-compatible trap/vector path.

## What's Needed

To complete this board support package, we need:

### 1. Memory Map
- [ ] ITCM base address and size
- [ ] DTCM base address and size
- [ ] Shared RAM base address and size
- [ ] MMIO peripheral region addresses
- [ ] Boot ROM location (if any)

**Resources**: BL808 datasheet, E902 technical reference manual

### 2. UART Configuration
- [ ] UART peripheral base address
- [ ] Register layout (16550-compatible? Custom?)
- [ ] Clock source and baud rate calculation
- [ ] Pin muxing requirements
- [ ] DMA support (if available)

### 3. Interrupt Controller
- [ ] PLIC base address (if present)
- [ ] Number of external interrupt sources
- [ ] Interrupt priority levels
- [ ] Core-local interrupts (CLINT) base address
- [ ] Inter-core interrupt mechanism (for E902 ↔ E907 ↔ C906 communication)

### 4. Clock Configuration
- [ ] E902 core clock frequency
- [ ] Peripheral clock domains
- [ ] PLL configuration registers
- [ ] Clock gating controls

### 5. Build and Debug Tools
- [ ] OpenOCD configuration for BL808 E902
- [ ] JTAG/SWD adapter setup
- [ ] Flash programming procedure
- [ ] GDB stub configuration

### 6. Startup Sequence
- [ ] Boot process from reset
- [ ] Clock initialization requirements
- [ ] Memory initialization (TCM enable, RAM init)
- [ ] Stack and heap placement strategy

## Current Implementation Status

| Component | Status | Notes |
|-----------|--------|-------|
| Cargo.toml | ✅ Done | Dependencies on kernel, hal, riscv-common |
| .cargo/config.toml | ✅ Done | Target: riscv32emc-unknown-none-elf |
| linker.ld | ✅ Partial | SDK memory regions ported; `.fw_header` region added below XIP |
| src/main.rs | ✅ Done | Entry point; console IRQ registered before interrupts are enabled |
| src/hal_impl/uart_bl808.rs | ✅ Partial | SDK-derived FIFO, clock, GPIO and RX interrupt access; `drain_irq` moves the FIFO into a software RX ring (`kernel::rx_ring`), IRQ handler registered in `main.rs`; not validated on hardware |
| src/hal_impl/interrupt.rs | ✅ Partial | SDK-derived CLIC register access |
| src/hal_impl/platform.rs | ✅ Partial | SDK-derived UART0 base, IRQ and GPIO mapping |
| openocd.cfg | ✅ Done | Derived from the SDK target config; starts a GDB server |
| openocd-runner.sh | ✅ Done | Delegates to `scripts/bl808_gdb.sh` |
| src/fw_header.rs | ✅ Done | 352-byte boot header in `.fw_header` |

## Building

```bash
cd crates/boards/bl808-e902
cargo build -Z build-std=core
```

**Note**: Workspace checking passes. Hardware execution still requires the
BL808 image header, boot flow and linker integration.

## Resources Needed

1. **BL808 Datasheet** - Memory map, peripheral addresses, clock tree
2. **E902 Core Manual** - TCM configuration, CSR registers, interrupt handling
3. **Bouffalo Lab SDK** - Existing linker scripts and initialization code
4. **OpenOCD Config** - JTAG configuration for BL808 E902 core
5. **Hardware Sample** - For testing and validation

## Next Steps

1. Obtain BL808 datasheet and technical documentation
2. Extract memory map and peripheral addresses
3. Update `linker.ld` with correct memory regions
4. Implement UART driver based on register layout
5. Configure interrupt controller (PLIC/CLINT)
6. Set up OpenOCD for hardware debugging
7. Test on actual BL808 hardware

## Related Boards

- **bl808-e907**: Application core (riscv32imafc) with FPU
- **bl808-c906**: High-performance core (riscv64imac) for Linux

## Producing a flashable image

The boot ROM only loads an image whose flash contents start with the 352-byte
boot header, so the linked ELF is not directly flashable. Pack it first:

```bash
cargo bl808-e902 --release
python3 scripts/bl808_pack_image.py \
  target/riscv32emc-unknown-none-elf/release/bl808-e902 bl808-e902.bin --verify
```

`--verify` re-reads the image and checks the three header CRCs, the recorded
image length and the magic codes, so a bad pack fails here instead of on
hardware.

## Flashing

Flashing goes through the boot ROM over UART, not through JTAG: the SDK's own
OpenOCD configs set `gdb_flash_program disable`. Strap **GPIO39 high** and reset
the board to enter UART download mode (BL808 datasheet, "启动选项"), then:

```bash
scripts/bl808_flash.sh bl808-e902 bl808-e902.bin --port /dev/ttyUSB0
```

The script drives Bouffalo Lab's `BLFlashCommand`; point `BLFLASH_CMD` at it if
it is not on `PATH`.

## Debugging over JTAG

```bash
scripts/bl808_gdb.sh bl808-e902
```

Then connect GDB to port 3333:

```bash
riscv32-unknown-elf-gdb target/riscv32emc-unknown-none-elf/release/bl808-e902
(gdb) target remote :3333
```

## Verification status

Not yet run on hardware. No BL808 board was attached when this support was
written, so the following are verified statically only:

* the image format, by comparing the packed header byte-for-byte against the
  SDK's `bflb_fw_post_proc` tool (magic, CRCs and image length all match);
* the ELF layout, via `scripts/check_bl808_images.py`;
* the OpenOCD configs load without syntax errors.

Still unverified: the actual boot, UART output, interrupt delivery, and the
flash/clock parameters in the header (they are the BL808 DK defaults and must
be changed for a board with a different SPI flash part).

## Bring-up failure checklist

Nothing here has been run on hardware, so this is the order to check when the
image does not boot. Work top to bottom: each step is cheap and rules out a
whole class of failure.

### 1. Did the boot ROM accept the image?

The chip must be strapped to boot from flash: **GPIO39 low** at reset (high
selects UART/USB download). If the image is rejected the core never reaches
`_start` and you see no output at all.

Confirm the flash contents start with a valid header:

```bash
xxd -l 352 bl808-e902.bin | head -4
```

The first four bytes must be `42 46 4e 50` (`"BFNP"`, magic `0x504e4642`).
Then re-verify the packed image:

```bash
python3 scripts/bl808_pack_image.py \
  target/riscv32emc-unknown-none-elf/release/bl808-e902 bl808-e902.bin --verify
```

`--verify` checks all three header CRCs and the recorded image length. A
failure here means the image was never written correctly — nothing else can
work until it passes.

### 2. Is the image at the right flash offset?

This image is linked for XIP at `0x58000000`, with the header at `0x57FFF000`.
The SDK's partition table places this core's firmware at flash offset
0x10000 (partition `FW`), and the header must sit 4 KiB below the XIP base in the *flash*
address space. Check `basic_cfg.group_image_offset` (header offset 132) is
`0x1000` and that the bytes at `0x1000` in the file are the image body, not
`0xff`.

### 3. Is the right core configured?

The header enables exactly one `cpu_cfg[]` entry: cpu_cfg[0] for this board. If
another index is set, the boot ROM starts a different core and this image never
runs. `scripts/check_bl808_images.py` asserts this.

### 4. No UART output, but the core is running?

Console is UART0 at `0x2000_A000` (GPIO14 TX / GPIO15 RX), IRQ 44, clock gate CGEN1 bit 16. Check in
this order:

* **Baud rate** — the driver configures 2,000,000 baud (8N1) from a 40 MHz
  XCLK. If the board's XTAL is not 40 MHz, `UART_CLOCK_HZ` in
  `src/hal_impl/uart_bl808.rs` is wrong and every byte is garbage.
* **Pin mux** — the TX/RX GPIO function select and the UART signal routing in
  `GLB_UART_CFG1`/`CFG2` must match the pins the board actually wires to its
  header. A different board revision may use different pins.
* **Clock gate** — without the gate bit the UART peripheral has no clock and
  the TX FIFO never drains, so `putc` spins forever (which looks like a hang,
  not an error).

### 5. Output appears, then input does nothing?

Console input is interrupt-driven: the trap entry is `bl808_clic_entry` (64-byte frame, RV32E: x1-x15), and the IRQ
handler must drain the RX FIFO and clear the receive-timeout status. If a
character is never echoed:

* confirm `console_irq_handler` is linked in (the check script asserts this);
* confirm the CLIC/PLIC entry for IRQ 44 is enabled and the priority
  threshold is 0;
* confirm the handler clears `INT_CLEAR` — an unacknowledged interrupt
  re-fires forever and the shell never returns to `poll()`.

### 6. Random corruption or a hang?

* **Random corruption or a hang under load** — the stack is 1 KiB and the
  worst case measured frame-by-frame from the linked image is 668 bytes: 592
  for the main loop (`kernel_main` → `Shell::run` → `dispatch_line` →
  `UptimeCommand` → 64-bit divide helpers) plus 76 for an interrupt landing at
  that deepest point. That leaves 356 bytes of headroom. `linker.ld` asserts
  the size, so a future change that outgrows it fails the link instead of
  corrupting DTCM at run time.

### 7. Trap with no output?

`bl808_default_trap` is a bare `wfi` loop, so an unexpected trap looks exactly
like a hang. Attach GDB and inspect `mcause`/`mepc`/`mtval`:

```bash
scripts/bl808_gdb.sh bl808-e902
```

`mcause` with the top bit set is an interrupt; otherwise it is an exception
(2 = illegal instruction, 5 = load access fault, 7 = store access fault).
`mepc` points at the faulting instruction.

### 8. Still stuck?

The header's SPI flash parameters (`io_mode`, `page_size`, erase commands,
timings) are the **BL808 DK defaults**. A board with a different flash part
will read back garbage from XIP even though the image was written correctly.
Compare against the SDK's `bsp/board/bl808dk/fw_header.c` and the flash part's
datasheet.
