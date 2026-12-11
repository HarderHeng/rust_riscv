/* BL808 E902 linker layout derived from SDK bl808_flash_m0.ld. */

OUTPUT_ARCH(riscv)
ENTRY(_start)

/* Kernel stack size. See the worst-case accounting next to `.stack` below. */
STACK_SIZE = 0x400;

/* The boot ROM reads the 352-byte image header from the 4 KiB that precedes
 * the XIP base, so `.fw_header` must live in its own region below XIP.
 * Without it the boot ROM refuses to load the image. */
MEMORY {
    FW_HEADER (rx)  : ORIGIN = 0x58000000 - 0x1000, LENGTH = 4K
    XIP  (rx)  : ORIGIN = 0x58000000, LENGTH = 32M
    ITCM (rx)  : ORIGIN = 0x62020000, LENGTH = 20K
    DTCM (rwx) : ORIGIN = 0x62025000, LENGTH = 4K
    RAM  (rwx) : ORIGIN = 0x6202A000, LENGTH = 24K
    WRAM (rwx) : ORIGIN = 0x22030000, LENGTH = 160K
    XRAM (rwx) : ORIGIN = 0x40000000, LENGTH = 16K
}

SECTIONS {
    /* Boot ROM image header. Kept in its own output section so the image
     * packer can find it at a fixed offset (0) of the flash image. */
    .fw_header : {
        __fw_header_start = .;
        KEEP(*(.fw_header))
        __fw_header_end = .;
    } > FW_HEADER

    ASSERT(SIZEOF(.fw_header) == 352, ".fw_header must be exactly 352 bytes")

    .text : {
        _stext = .;
        KEEP(*(.text.start))
        *(.text .text.*)
        _etext = .;
    } > XIP

    .rodata ALIGN(8) : {
        *(.rodata .rodata.*)
        *(.srodata .srodata.*)
    } > XIP

    /* CLIC vector table (`mtvt`, 64-byte aligned). Placed explicitly and before
     * `_sidata`: as an orphan section it landed after `_sidata` was computed, so
     * a non-trivial `.data` load image overlapped it and the link failed. */
    .vector ALIGN(64) : {
        KEEP(*(.vector))
    } > XIP

    _sidata = ALIGN(., 4);
    .data ORIGIN(RAM) : AT(_sidata) {
        . = ALIGN(4);
        _sdata = .;
        *(.data .data.*)
        *(.sdata .sdata.*)
        _edata = ALIGN(4);
    } > RAM

    .bss ALIGN(4) (NOLOAD) : {
        _sbss = .;
        *(.bss .bss.*)
        *(.sbss .sbss.*)
        *(COMMON)
        _ebss = ALIGN(4);
    } > RAM

    .stack ORIGIN(DTCM) (NOLOAD) : {
        _stack_bottom = .;
        . += STACK_SIZE;
        _stack_top = .;
    } > DTCM

    /* Worst-case stack use measured frame-by-frame from the linked release
     * image (each figure is a `addi sp, sp, -N` read from the disassembly):
     *
     *   kernel_main              292   (never returns, so it stays allocated)
     *   Shell::run               180   (poll inlined; holds the 256-byte input
     *                                  buffer)
     *   dispatch_line             12   (its two -0xc frames are sequential)
     *   UptimeCommand::execute    48   (deepest handler; others are 32/28/24/4/0)
     *   OUTLINED_FUNCTION_173     24   (__udivdi3 prologue for 64-bit divide)
     *   u64_div_rem               36   (compiler_builtins, via OUTLINED_214)
     *   ------------------------------
     *   main-loop depth          592
     *   + bl808_clic_entry        64   (async; RV32E saves x1-x15)
     *   + console_irq_handler     12   (async; dispatch_clic_irq is frame-less)
     *   = worst case             668
     *
     * 1 KiB (the SDK default) leaves 356 bytes of headroom. The assert keeps a
     * later change from silently outgrowing the stack.
     */
    ASSERT(STACK_SIZE >= 668 + 256, "stack too small for measured worst-case depth")

    _heap_start = ALIGN(ADDR(.bss) + SIZEOF(.bss), 4);
    _heap_end = ORIGIN(RAM) + LENGTH(RAM);

    /DISCARD/ : {
        *(.eh_frame .eh_frame_hdr)
        *(.comment)
    }
}
