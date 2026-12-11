/* BL808 C906/D0 linker layout derived from SDK bl808_flash_d0.ld. */

OUTPUT_ARCH(riscv)
ENTRY(_start)

/* Kernel stack size. See the worst-case accounting next to `.stack` below. */
STACK_SIZE = 0x800; /* 2 KiB */

/* The boot ROM reads the 352-byte image header from the 4 KiB that precedes
 * the XIP base, so `.fw_header` must live in its own region below XIP.
 * Without it the boot ROM refuses to load the image. */
MEMORY {
    FW_HEADER (rx)  : ORIGIN = 0x58000000 - 0x1000, LENGTH = 4K
    XIP  (rx)  : ORIGIN = 0x58000000, LENGTH = 32M
    ITCM (rx)  : ORIGIN = 0x3EFF0000, LENGTH = 28K
    DTCM (rwx) : ORIGIN = 0x3EFF7000, LENGTH = 4K
    RAM  (rwx) : ORIGIN = 0x3EFF8000, LENGTH = 64K
    XRAM (rwx) : ORIGIN = 0x40004000, LENGTH = 16K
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

    _sidata = ALIGN(., 8);
    .data ORIGIN(RAM) : AT(_sidata) {
        . = ALIGN(8);
        _sdata = .;
        *(.data .data.*)
        *(.sdata .sdata.*)
        _edata = ALIGN(8);
    } > RAM

    .bss ALIGN(8) (NOLOAD) : {
        _sbss = .;
        *(.bss .bss.*)
        *(.sbss .sbss.*)
        *(COMMON)
        _ebss = ALIGN(8);
    } > RAM

    .stack ORIGIN(DTCM) (NOLOAD) : {
        _stack_bottom = .;
        . += STACK_SIZE;
        _stack_top = .;
    } > DTCM

    /* Worst-case stack use measured frame-by-frame from the linked release
     * image (each figure is a `addi sp, sp, -N` read from the disassembly):
     *
     *   kernel_main              336   (never returns, so it stays allocated)
     *   Shell::run               416   (poll inlined; holds the 256-byte input
     *                                  buffer; RV64 slots are 8 bytes)
     *   dispatch_line             32
     *   UptimeCommand::execute    80   (deepest handler; RV64 divides in
     *                                  hardware, so no __udivdi3)
     *   ------------------------------
     *   main-loop depth          864
     *   + bl808_trap_entry       256   (async; saves x1-x31 + mepc)
     *   + dispatch_current_trap   32   (async; unlike the CLIC path this one
     *                                  allocates a frame)
     *   + console_irq_handler     32   (async)
     *   = worst case            1184
     *
     * The SDK's 1 KiB default (`StackSize = 0x0400`) overflows here, so the
     * stack is 2 KiB. DTCM is 4 KiB and holds nothing else, so there is room.
     * The assert below fails the link if the stack ever stops covering the
     * measured worst case plus headroom.
     */
    ASSERT(STACK_SIZE >= 1184 + 512, "stack too small for measured worst-case depth")

    _heap_start = ALIGN(ADDR(.bss) + SIZEOF(.bss), 8);
    _heap_end = ORIGIN(RAM) + LENGTH(RAM);

    /DISCARD/ : {
        *(.eh_frame .eh_frame_hdr)
        *(.comment)
    }
}
