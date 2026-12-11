# BL808 C906 Board Support (riscv64imac)

## Overview

This crate provides bare-metal support for the **BL808 C906 core** - the high-performance 64-bit RISC-V processor on the Bouffalo Lab BL808 SoC, designed primarily for running Linux but capable of bare-metal execution.

**Status**: PARTIAL - image header and flash/debug flow in place; not yet run on hardware

**Target**: `riscv64imac-unknown-none-elf`
- **I**: Integer base instruction set (64-bit)
- **M**: Integer multiplication/division
- **A**: Atomic instructions
- **C**: Compressed instructions (16-bit)

## Core Specifications

- **Architecture**: RISC-V RV64IMAC (T-Head C906)
- **Vendor**: T-Head (Alibaba Group)
- **Purpose**: High-performance application processor, typically runs Linux
- **Memory**: Large DRAM (often 16MB+), no TCM
- **Cache**: I-cache and D-cache (sizes TBD)
- **Typical Use Cases**: Linux, embedded applications, multimedia processing

## SDK-Derived Hardware Facts

- D0 RAM: `0x3EF8_0000..0x3F08_8000` (512 KiB DRAM + 32 KiB VRAM)
- UART3: `0x3000_2000`, IRQ `20`, GPIO16/17 with SDK GPIO function 21
- UART: Bouffalo FIFO UART, DSP XCLK-based 2,000,000 baud 8N1
- C906 PLIC: `0xE000_0000`; M-mode enable `+0x2000`, threshold `+0x200000`, claim/complete `+0x200004`

The remaining platform work is the SDK image header/XIP linker integration,
cache/MMU startup and a C906-compatible trap/vector path.

## What's Needed

To complete this board support package, we need:

### 1. Memory Map
- [ ] Main RAM base address and size (typically 16MB or more)
- [ ] MMIO peripheral region addresses
- [ ] Shared memory regions with E902 and E907 cores
- [ ] Cache-coherent memory regions (if multi-core cache coherency supported)
- [ ] Reserved regions (for bootloader, OpenSBI, etc.)

**Resources**: BL808 datasheet, C906 technical reference manual

### 2. C906-Specific Features
- [ ] T-Head custom extensions (if any)
- [ ] Cache configuration registers (I-cache, D-cache)
- [ ] MMU/TLB configuration (for potential Linux support)
- [ ] Performance monitoring unit (PMU) registers
- [ ] Power management features

### 3. UART Configuration
- [ ] UART peripheral base address (likely shared with E902/E907)
- [ ] Register layout (16550-compatible? Custom?)
- [ ] Clock source and baud rate calculation
- [ ] Pin muxing requirements
- [ ] DMA support for high-speed transfers

### 4. Interrupt Controller
- [ ] PLIC base address
- [ ] Number of external interrupt sources
- [ ] Interrupt priority levels
- [ ] Core-local interrupts (CLINT) base address
- [ ] Inter-core interrupt mechanism (C906 ↔ E902 and C906 ↔ E907)
- [ ] S-mode interrupt delegation (for potential Linux support)

### 5. Clock Configuration
- [ ] C906 core clock frequency (typically highest on SoC)
- [ ] Peripheral clock domains
- [ ] PLL configuration registers
- [ ] Clock gating controls

### 6. Build and Debug Tools
- [ ] OpenOCD configuration for BL808 C906 (T-Head core)
- [ ] JTAG/SWD adapter setup
- [ ] Flash programming procedure
- [ ] GDB stub configuration with 64-bit support
- [ ] T-Head vendor tools compatibility

### 7. Startup Sequence
- [ ] Boot process from reset (M-mode entry point)
- [ ] Clock initialization requirements
- [ ] Cache initialization (enable I-cache, D-cache)
- [ ] MMU setup (if needed for bare-metal)
- [ ] Memory initialization
- [ ] Stack and heap placement strategy
- [ ] Transition to S-mode (if supporting Linux compatibility)

## Current Implementation Status

| Component | Status | Notes |
|-----------|--------|-------|
| Cargo.toml | ✅ Done | Dependencies on kernel, hal, riscv-common |
| .cargo/config.toml | ✅ Done | Target: riscv64imac-unknown-none-elf |
| linker.ld | ✅ Partial | SDK memory regions ported; `.fw_header` region added below XIP |
| src/main.rs | ✅ Done | Entry point; console IRQ registered before interrupts are enabled |
| src/hal_impl/uart_bl808.rs | ✅ Partial | SDK-derived FIFO, clock, GPIO and RX interrupt access; `drain_irq` moves the FIFO into a software RX ring (`kernel::rx_ring`), IRQ handler registered in `main.rs`; not validated on hardware |
| src/hal_impl/interrupt.rs | ✅ Partial | SDK-derived C906 PLIC register access |
| src/hal_impl/platform.rs | ✅ Partial | SDK-derived UART3 base, IRQ and GPIO mapping |
| openocd-runner.sh | ⚠️ Placeholder | Need OpenOCD config for T-Head core |

## Building

```bash
cd crates/boards/bl808-c906
cargo build
```

**Note**: Workspace checking passes. Hardware execution still requires the
BL808 image header, boot flow, linker and cache/MMU integration.

## T-Head C906 Core Notes

The C906 is a **T-Head (Alibaba) custom RISC-V core**, not a SiFive or standard design. This means:

1. **Custom Extensions**: May include T-Head-specific ISA extensions
2. **Cache Design**: T-Head custom cache controller
3. **Debugging**: May require T-Head-specific debug tools
4. **Linux Support**: Primary use case is running Linux with OpenSBI

### Linux vs Bare-Metal

While the C906 is designed for Linux, bare-metal is possible:
- **M-mode**: Direct hardware access (what this crate targets)
- **S-mode**: Supervisor mode (requires M-mode firmware like OpenSBI)
- **U-mode**: User mode (requires OS)

For bare-metal, we operate in M-mode with full hardware control.

## Architecture Differences (64-bit)

Key differences from the 32-bit E902/E907 cores:

1. **Pointer Size**: 64-bit pointers (8 bytes vs 4 bytes)
2. **Register Width**: 64-bit general-purpose registers (x0-x31)
3. **Address Space**: Can address much larger memory
4. **Performance**: Higher clock speed and more powerful pipeline
5. **Memory**: Typically has more DRAM available

## Resources Needed

1. **BL808 Datasheet** - Memory map, peripheral addresses, clock tree
2. **T-Head C906 Manual** - Core architecture, custom extensions, cache
3. **Bouffalo Lab SDK** - Existing linker scripts and initialization code
4. **OpenOCD Config** - JTAG configuration for T-Head C906
5. **Hardware Sample** - For testing and validation
6. **OpenSBI** - If supporting S-mode or Linux compatibility

## Next Steps

1. Obtain BL808 datasheet and T-Head C906 technical documentation
2. Extract memory map and peripheral addresses
3. Update `linker.ld` with correct memory regions
4. Implement UART driver based on register layout
5. Configure interrupt controller (PLIC/CLINT)
6. Set up cache initialization sequence
7. Set up OpenOCD for hardware debugging (T-Head tools)
8. Test on actual BL808 hardware
9. Validate 64-bit pointer handling
10. Consider MMU setup for advanced memory management

## Related Boards

- **bl808-e902**: Low-power M0 core (riscv32emc) for auxiliary tasks
- **bl808-e907**: Application core (riscv32imafc) with hardware FPU

## Multi-Core Communication

The BL808 is a heterogeneous multi-core SoC with three different RISC-V cores. For inter-core communication:

- [ ] Shared memory protocol with E902/E907
- [ ] Inter-processor interrupts (IPI) mechanism
- [ ] Mailbox hardware (if present)
- [ ] Cache coherency considerations

## Producing a flashable image

The boot ROM only loads an image whose flash contents start with the 352-byte
boot header, so the linked ELF is not directly flashable. Pack it first:

```bash
cargo bl808-c906 --release
python3 scripts/bl808_pack_image.py \
  target/riscv64imac-unknown-none-elf/release/bl808-c906 bl808-c906.bin --verify
```

`--verify` re-reads the image and checks the three header CRCs, the recorded
image length and the magic codes, so a bad pack fails here instead of on
hardware.

## Flashing

Flashing goes through the boot ROM over UART, not through JTAG: the SDK's own
OpenOCD configs set `gdb_flash_program disable`. Strap **GPIO39 high** and reset
the board to enter UART download mode (BL808 datasheet, "启动选项"), then:

```bash
scripts/bl808_flash.sh bl808-c906 bl808-c906.bin --port /dev/ttyUSB0
```

The script drives Bouffalo Lab's `BLFlashCommand`; point `BLFLASH_CMD` at it if
it is not on `PATH`.

## Debugging over JTAG

```bash
scripts/bl808_gdb.sh bl808-c906
```

Then connect GDB to port 3333:

```bash
riscv64-unknown-elf-gdb target/riscv64imac-unknown-none-elf/release/bl808-c906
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
xxd -l 352 bl808-c906.bin | head -4
```

The first four bytes must be `42 46 4e 50` (`"BFNP"`, magic `0x504e4642`).
Then re-verify the packed image:

```bash
python3 scripts/bl808_pack_image.py \
  target/riscv64imac-unknown-none-elf/release/bl808-c906 bl808-c906.bin --verify
```

`--verify` checks all three header CRCs and the recorded image length. A
failure here means the image was never written correctly — nothing else can
work until it passes.

### 2. Is the image at the right flash offset?

This image is linked for XIP at `0x58000000`, with the header at `0x57FFF000`.
The SDK's partition table places this core's firmware at flash offset
0x100000 (`CONFIG_D0_FLASH_ADDR`), and the header must sit 4 KiB below the XIP base in the *flash*
address space. Check `basic_cfg.group_image_offset` (header offset 132) is
`0x1000` and that the bytes at `0x1000` in the file are the image body, not
`0xff`.

### 3. Is the right core configured?

The header enables exactly one `cpu_cfg[]` entry: cpu_cfg[2] for this board. If
another index is set, the boot ROM starts a different core and this image never
runs. `scripts/check_bl808_images.py` asserts this.

### 4. No UART output, but the core is running?

Console is UART3 at `0x3000_2000` (GPIO16 TX / GPIO17 RX (function 21)), IRQ 20, clock gate MM_GLB clock route. Check in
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

Console input is interrupt-driven: the trap entry is `bl808_trap_entry` (256-byte frame, RV64, direct mode), and the IRQ
handler must drain the RX FIFO and clear the receive-timeout status. If a
character is never echoed:

* confirm `console_irq_handler` is linked in (the check script asserts this);
* confirm the CLIC/PLIC entry for IRQ 20 is enabled and the priority
  threshold is 0;
* confirm the handler clears `INT_CLEAR` — an unacknowledged interrupt
  re-fires forever and the shell never returns to `poll()`.

* **No output and no trap** — the D0 core is a secondary core: it is started by
  the M0/LP image, not by a power-on reset. Two things follow:

  - The header's `basic_cfg.power_on_mm` bit requests that the multimedia
    domain be powered on. If the D0 image is flashed alone the core may never
    start.
  - The SDK's D0 `SystemInit` **blocks forever** until the M0/LP side writes
    `IPC_SYNC_ADDR1` and `IPC_SYNC_ADDR2` (XRAM `0x40000000` / `0x40000004`)
    with `IPC_SYNC_FLAG` (`0x12345678`). This image deliberately does **not**
    block on that: without a companion M0/LP firmware writing those flags the
    core would hang with no output and nothing to debug. If your M0/LP image
    does perform that handshake and you want the D0 to wait for it, add the
    loop before `j kernel_main`.

  Flash an M0/LP image that brings up the MM domain first.

* **Interrupt fires before `kernel_main`** — `_start` clears `mie` and `mip`
  before setting `mtvec`, because the D0 is started by another core and can
  inherit interrupt state from a previous run. If you see a jump to a garbage
  address at boot, confirm those two `csrw` instructions still precede the
  `mtvec` write.

### 6. Random corruption or a hang?

* **Random corruption or a hang under load** — the worst case measured frame-by-frame from the linked image is
    1184 bytes: 864 for the main loop (`kernel_main` → `Shell::run` →
  `dispatch_line` → `UptimeCommand`) plus 320 for an interrupt landing at that
  deepest point. RV64 slots make every frame larger, and this **overflowed the
  SDK's 1 KiB default**, so the stack is now 2 KiB (DTCM is 4 KiB and holds
  nothing else). That leaves 864 bytes of headroom.
  `linker.ld` asserts the size, so a future change that outgrows it fails the link instead of
  corrupting DTCM at run time.

### 7. Trap with no output?

`bl808_default_trap` is a bare `wfi` loop, so an unexpected trap looks exactly
like a hang. Attach GDB and inspect `mcause`/`mepc`/`mtval`:

```bash
scripts/bl808_gdb.sh bl808-c906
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
