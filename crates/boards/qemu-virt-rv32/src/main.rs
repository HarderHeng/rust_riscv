//! QEMU virt-rv32 board entry point.
//!
//! This binary crate ties together:
//! - The platform-agnostic kernel
//! - The HAL trait implementations for QEMU virt
//! - RISC-V startup code
//! - Board-specific configuration

#![no_std]
#![no_main]

mod commands;
mod hal_impl;
mod platform;
mod startup;

use core::sync::atomic::{AtomicU32, Ordering};

use hal_impl::{Clint, MTIME_HZ};
use platform::QemuVirtPlatform;

// ---------------------------------------------------------------------------
// Global platform instance
// ---------------------------------------------------------------------------

/// Global static platform instance.
///
/// This is safe because:
/// - QemuVirtPlatform is Sync (can be shared between threads/contexts)
/// - All hardware access uses volatile operations
/// - QEMU virt is a single-core machine in this configuration
pub(crate) static PLATFORM: QemuVirtPlatform = QemuVirtPlatform::new();

const TICK_HZ: u64 = 100;
static TICKS: AtomicU32 = AtomicU32::new(0);

fn timer_tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
    Clint::new().set_timeout(0, MTIME_HZ / TICK_HZ);
}

fn uptime_seconds() -> u64 {
    TICKS.load(Ordering::Relaxed) as u64 / TICK_HZ
}

/// Console IRQ: drain UART FIFO into the soft RX ring (or ack virtio), so PLIC
/// claim/complete can finish and `wfi` can sleep until the next character.
/// Shell `poll`/`run` remain the backup consumer via `try_getc`.
fn console_irq_handler(_irq: u32) {
    use hal::Platform;
    PLATFORM.console().drain_irq();
}

// ---------------------------------------------------------------------------
// ---------------------------------------------------------------------------
// Kernel entry point
// ---------------------------------------------------------------------------

/// Kernel entry point called from startup code.
///
/// This is called after:
/// - Stack pointer is initialized
/// - BSS section is zeroed
///
/// This function never returns.
#[no_mangle]
extern "C" fn kernel_main() -> ! {
    use hal::{InterruptController, Platform, SerialPort};

    // Early console init for startup messages
    PLATFORM.console().init();
    PLATFORM
        .console()
        .puts("\r\n[BOARD] QEMU virt-rv32 initializing...\r\n");

    // Register PLIC claim/complete handlers with the trap system
    kernel::trap::register_claim_handler(|| {
        // PLIC returns Option<u32>, convert to u32 (0 means no interrupt)
        PLATFORM.interrupt_controller().claim().unwrap_or(0)
    });

    kernel::trap::register_complete_handler(|irq| {
        PLATFORM.interrupt_controller().complete(irq);
    });

    kernel::trap::register_timer_handler(timer_tick);
    kernel::time::register_uptime_source(uptime_seconds);
    Clint::new().set_timeout(0, MTIME_HZ / TICK_HZ);
    kernel::trap::enable_timer_interrupt();

    // Report exceptions and unhandled interrupts on the console instead of
    // halting silently.
    kernel::trap::register_fatal_handler(fatal_trap);

    // Register console IRQ drain (UART0=10 or virtio=1). Required so the
    // pending RX condition is cleared; without this, MEI re-fires forever.
    let console_irq = PLATFORM.console_irq();
    kernel::trap::register_irq_handler(console_irq, console_irq_handler)
        .expect("console IRQ registration failed");

    // Hand off to kernel
    kernel::kernel_main(&PLATFORM, commands::COMMANDS, "riscv32> ")
}

// ---------------------------------------------------------------------------
// Panic handler
// ---------------------------------------------------------------------------

use core::panic::PanicInfo;

/// Print an unsigned decimal without allocation (panic / early boot).
fn put_usize(n: usize) {
    use hal::{Platform, SerialPort};

    if n == 0 {
        PLATFORM.console().putc(b'0');
        return;
    }
    let mut digits = [0u8; 20];
    let mut len = 0;
    let mut value = n;
    while value != 0 {
        digits[len] = b'0' + (value % 10) as u8;
        value /= 10;
        len += 1;
    }
    while len != 0 {
        len -= 1;
        PLATFORM.console().putc(digits[len]);
    }
}

/// Print an unsigned value as `0x`-prefixed hex without allocation.
fn put_hex(n: usize) {
    use hal::{Platform, SerialPort};

    const HEX: &[u8; 16] = b"0123456789abcdef";
    PLATFORM.console().puts("0x");
    if n == 0 {
        PLATFORM.console().putc(b'0');
        return;
    }
    let mut digits = [0u8; 16];
    let mut len = 0;
    let mut value = n;
    while value != 0 {
        digits[len] = HEX[value & 0xf];
        value >>= 4;
        len += 1;
    }
    while len != 0 {
        len -= 1;
        PLATFORM.console().putc(digits[len]);
    }
}

/// Reports an unrecoverable trap (exception, or an unhandled interrupt).
///
/// The kernel cannot touch board MMIO, so it hands the trap context to this
/// board-supplied handler. Before this existed an exception halted silently,
/// which left a crash with no diagnostic on the console.
fn fatal_trap(mcause: usize, mepc: usize, mtval: usize, reason: &str) -> ! {
    use hal::{Platform, SerialPort};

    PLATFORM.console().puts("\r\n\r\n");
    PLATFORM.console().puts("!!! FATAL TRAP !!!\r\n");
    PLATFORM.console().puts("Reason : ");
    PLATFORM.console().puts(reason);
    PLATFORM.console().puts("\r\n");
    PLATFORM.console().puts("mcause : ");
    put_hex(mcause);
    PLATFORM.console().puts("\r\n");
    PLATFORM.console().puts("mepc   : ");
    put_hex(mepc);
    PLATFORM.console().puts("\r\n");
    PLATFORM.console().puts("mtval  : ");
    put_hex(mtval);
    PLATFORM.console().puts("\r\n");
    PLATFORM.console().puts("\r\nSystem halted.\r\n");

    loop {
        unsafe {
            core::arch::asm!("wfi");
        }
    }
}

/// Adapter that lets `core::fmt` write straight to the console.
///
/// The panic handler must not allocate, and `write!` into a `fmt::Write`
/// adapter needs no allocation: each piece is forwarded to `puts` as it is
/// produced.
struct ConsoleWriter;

impl core::fmt::Write for ConsoleWriter {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        use hal::{Platform, SerialPort};

        PLATFORM.console().puts(s);
        Ok(())
    }
}

/// Panic handler that prints panic information to the console.
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    use core::fmt::Write as _;

    use hal::{Platform, SerialPort};

    PLATFORM.console().puts("\r\n\r\n");
    PLATFORM.console().puts("!!! KERNEL PANIC !!!\r\n");

    if let Some(location) = info.location() {
        PLATFORM.console().puts("Location: ");
        PLATFORM.console().puts(location.file());
        PLATFORM.console().puts(":");
        put_usize(location.line() as usize);
        PLATFORM.console().puts(":");
        put_usize(location.column() as usize);
        PLATFORM.console().puts("\r\n");
    }

    // `message()` returns `PanicMessage` directly on this toolchain, so the
    // real panic text is available and is printed here. Reporting it is what
    // makes a crash diagnosable; the previous fixed placeholder hid it.
    PLATFORM.console().puts("Message: ");
    // A formatting failure cannot be reported from a panic handler; the
    // location above still identifies the failure.
    let _ = write!(ConsoleWriter, "{}", info.message());
    PLATFORM.console().puts("\r\n");

    PLATFORM.console().puts("\r\nSystem halted.\r\n");

    // Halt forever
    loop {
        unsafe {
            core::arch::asm!("wfi");
        }
    }
}
