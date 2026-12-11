/* BL808 E907 linker layout derived from SDK bl808_flash_lp.ld. */

OUTPUT_ARCH(riscv)
ENTRY(_start)

/* Kernel stack size. See the worst-case accounting next to `.stack` below. */
STACK_SIZE = 0x800;

/* The boot ROM reads the 352-byte image header from the 4 KiB that precedes the
 * XIP base, so `.fw_header` must live in its own region below XIP. Without it
 * the boot ROM refuses to load the image. */
MEMORY {
    FW_HEADER (rx)  : ORIGIN = 0x58020000 - 0x1000, LENGTH = 4K
    XIP  (rx)  : ORIGIN = 0x58020000, LENGTH = 1M
    ITCM (rx)  : ORIGIN = 0x2202C000, LENGTH = 16K
    DTCM (rwx) : ORIGIN = 0x22030000, LENGTH = 16K
    RAM  (rwx) : ORIGIN = 0x22034000, LENGTH = 16K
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
     *   kernel_main              304   (never returns, so it stays allocated)
     *   Shell::run               192   (poll inlined; holds the 256-byte input
     *                                  buffer)
     *   dispatch_line             16
     *   UptimeCommand             64   (frame via OUTLINED_FUNCTION_2)
     *   __udivdi3                 32   (no hardware 64-bit divide on RV32)
     *   u64_div_rem               32   (via OUTLINED_FUNCTION_72)
     *   ------------------------------
     *   main-loop depth          640
     *   + bl808_clic_entry       272   (async; saves x1-x31 + f0-f31 + fcsr)
     *   + console_irq_handler     16   (async; dispatch_clic_irq is frame-less)
     *   = worst case             928
     *
     * The FPU trap frame dominates the margin, which is why the 1 KiB SDK
     * default is tight here. Raised to 2 KiB; DTCM is 16 KiB and holds
     * nothing else. The assert guards against a later regression.
     */
    ASSERT(STACK_SIZE >= 928 + 512, "stack too small for measured worst-case depth")

    _heap_start = ALIGN(ADDR(.bss) + SIZEOF(.bss), 4);
    _heap_end = ORIGIN(RAM) + LENGTH(RAM);

    /DISCARD/ : {
        *(.eh_frame .eh_frame_hdr)
        *(.comment)
    }
}
