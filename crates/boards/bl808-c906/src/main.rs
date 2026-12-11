#![no_std]
#![no_main]

mod fw_header;
mod hal_impl;
mod startup;

use core::panic::PanicInfo;
use hal::{InterruptController, Platform, SerialPort};
use hal_impl::Bl808C906Platform;

/// Global platform instance.
static PLATFORM: Bl808C906Platform = Bl808C906Platform::new();

/// Console RX interrupt: moves the UART FIFO into the software RX ring and
/// acknowledges the source so the interrupt does not re-fire.
fn console_irq_handler(_irq: u32) {
    PLATFORM.console().drain_irq();
}

/// Kernel entry point called from this board's own `_start` in `startup.rs`.
#[no_mangle]
pub extern "C" fn kernel_main() -> ! {
    PLATFORM.console().init();
    kernel::identity::register_platform_identity(PLATFORM.name(), PLATFORM.arch());
    PLATFORM
        .console()
        .puts("BL808 C906 (riscv64imac) - High-Performance 64-bit Core\r\n");
    PLATFORM
        .console()
        .puts("Platform: SDK-derived UART mapping; boot/linker integration pending\r\n");
    PLATFORM
        .console()
        .puts("Note: This core typically runs Linux, but can run bare-metal kernels\r\n");

    kernel::trap::register_claim_handler(|| PLATFORM.interrupt_controller().claim().unwrap_or(0));
    kernel::trap::register_complete_handler(|irq| {
        PLATFORM.interrupt_controller().complete(irq);
    });

    // Must be in place before any interrupt is enabled below.
    kernel::trap::register_irq_handler(PLATFORM.console_irq(), console_irq_handler)
        .expect("console IRQ registration failed");

    let controller = PLATFORM.interrupt_controller();
    controller.set_threshold(0);
    controller.set_priority(PLATFORM.console_irq(), 1);
    controller.enable_irq(PLATFORM.console_irq());
    PLATFORM.console().enable_rx_interrupt();
    kernel::trap::enable_external_interrupts();
    kernel::trap::enable_global_interrupts();

    let io = kernel::PlatformIO::new(&PLATFORM);
    let mut shell = kernel::shell::Shell::new(io, kernel::shell::commands::COMMANDS, "c906> ");
    shell.run()
}

/// Placeholder panic handler that halts the core.
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {
        unsafe { core::arch::asm!("wfi") }
    }
}
