//! UART 16550A driver for the QEMU `virt` machine.
//!
//! UART0 is memory-mapped at 0x1000_0000.
//! All register accesses use `read_volatile` / `write_volatile` to prevent
//! the compiler from caching or reordering MMIO reads and writes.

use hal::SerialPort;

// ---------------------------------------------------------------------------
// Hardware constants
// ---------------------------------------------------------------------------

/// Register offsets relative to the UART base address (byte-addressable).
mod reg {
    /// Transmit Holding Register (W) / Receive Buffer Register (R).
    pub const THR: usize = 0;
    pub const RBR: usize = 0;
    /// Interrupt Enable Register.
    pub const IER: usize = 1;
    /// Interrupt Identification Register (R) / FIFO Control Register (W).
    pub const FCR: usize = 2;
    /// Line Control Register.
    pub const LCR: usize = 3;
    /// Modem Control Register.
    pub const MCR: usize = 4;
    /// Line Status Register (R).
    pub const LSR: usize = 5;
    /// Divisor Latch LSB (when DLAB=1).
    pub const DLL: usize = 0;
    /// Divisor Latch MSB (when DLAB=1).
    pub const DLM: usize = 1;
}

/// IER bit 0 — Received Data Available Interrupt Enable.
const IER_RDA: u8 = 1 << 0;
/// LSR bit 0 — Data Ready (RX has data).
const LSR_DATA_READY: u8 = 1 << 0;
/// LSR bit 5 — Transmitter Holding Register Empty (TX ready).
const LSR_TX_IDLE: u8 = 1 << 5;
/// LCR bit 7 — Divisor Latch Access Bit (enables baud-rate registers).
const LCR_DLAB: u8 = 1 << 7;

/// UART input clock in Hz.
///
/// QEMU's `virt` machine declares `clock-frequency = 3686400` for its
/// `ns16550a` node (verified against the device tree QEMU itself emits).
/// This is *not* the 1.8432 MHz a bare 16550A crystal would give.
///
/// If you change this, update `docs/architecture/memory-map.md` too. Nothing
/// here can check that constant against the hardware: a wrong clock yields a
/// divisor that is wrong in the same way, so the build still succeeds. What
/// deriving the divisor does prevent is the divisor and the clock drifting
/// apart, which is exactly how the previous hardcoded value went wrong.
pub const UART_CLOCK_HZ: u32 = 3_686_400;

/// Target baud rate.
pub const UART_BAUD_RATE: u32 = 38_400;

/// Baud-rate divisor: `clock / (16 × baud)`, rounded to nearest.
///
/// With the documented 3.6864 MHz clock this is 6. The previous hardcoded 3
/// was derived from a 1.8432 MHz clock and produced 76800 baud — twice the
/// documented rate. QEMU's virtual serial does not enforce baud timing, so
/// that went unnoticed; real 16550A hardware would have framed every byte
/// wrong.
pub const BAUD_DIVISOR: u32 = (UART_CLOCK_HZ + (16 * UART_BAUD_RATE / 2)) / (16 * UART_BAUD_RATE);

// Guards the divisor arithmetic: it must fit the 16-bit latch, and rounding
// must not lose more than 2% of the target baud rate.
//
// This does *not* validate `UART_CLOCK_HZ` — see its documentation. It catches
// a divisor that is wrong for the declared clock, not a clock that is wrong
// for the hardware.
const _: () = {
    assert!(BAUD_DIVISOR > 0 && BAUD_DIVISOR <= 0xffff);
    let actual = UART_CLOCK_HZ / (16 * BAUD_DIVISOR);
    assert!(
        actual.abs_diff(UART_BAUD_RATE) * 50 <= UART_BAUD_RATE,
        "baud rate error exceeds 2%"
    );
};

// ---------------------------------------------------------------------------
// Uart16550a type
// ---------------------------------------------------------------------------

/// A handle to a memory-mapped 16550A UART peripheral.
pub struct Uart16550a {
    base: usize,
}

impl Uart16550a {
    /// Creates a handle for the UART mapped at `base`.
    #[allow(dead_code)]
    pub const fn new(base: usize) -> Self {
        Self { base }
    }

    // --- register access ----------------------------------------------------

    #[inline]
    fn read(&self, offset: usize) -> u8 {
        unsafe { core::ptr::read_volatile((self.base + offset) as *const u8) }
    }

    #[inline]
    fn write(&self, offset: usize, val: u8) {
        unsafe { core::ptr::write_volatile((self.base + offset) as *mut u8, val) }
    }
}

impl SerialPort for Uart16550a {
    /// Initializes the UART to 38400 8N1 with TX/RX FIFOs enabled.
    fn init(&self) {
        self.write(reg::IER, 0x00); // disable all interrupts

        self.write(reg::LCR, LCR_DLAB); // enable divisor latch (bit 7=1)

        // The divisor is derived from the clock rather than hardcoded, so the
        // baud rate cannot silently drift from the documented one again.
        self.write(reg::DLL, BAUD_DIVISOR as u8); // divisor low byte
        self.write(reg::DLM, (BAUD_DIVISOR >> 8) as u8); // divisor high byte

        // LCR = 0x03: 8 data bits (bits 1-0=11), no parity (bit 3=0), 1 stop bit (bit 2=0), DLAB cleared (bit 7=0)
        self.write(reg::LCR, 0x03);
        // FCR = 0x07: enable FIFO, clear RX/TX FIFOs, RX trigger level 1 byte (bits 7-6=00).
        // A 14-byte trigger delays IRQs for short interactive input.
        self.write(reg::FCR, 0x07);
        // MCR = 0x03: assert DTR (bit 0=1) + RTS (bit 1=1)
        self.write(reg::MCR, 0x03);
    }

    /// Transmits one byte, blocking until the TX holding register is empty.
    fn putc(&self, byte: u8) {
        while self.read(reg::LSR) & LSR_TX_IDLE == 0 {}
        self.write(reg::THR, byte);
    }

    /// Tries to read one byte from the RX FIFO without blocking.
    fn try_getc(&self) -> Option<u8> {
        if self.read(reg::LSR) & LSR_DATA_READY != 0 {
            Some(self.read(reg::RBR))
        } else {
            None
        }
    }

    /// Enables RX data available interrupt.
    fn enable_rx_interrupt(&self) {
        let mut ier = self.read(reg::IER);
        ier |= IER_RDA;
        self.write(reg::IER, ier);
    }

    /// Disables RX data available interrupt.
    fn disable_rx_interrupt(&self) {
        let mut ier = self.read(reg::IER);
        ier &= !IER_RDA;
        self.write(reg::IER, ier);
    }
}

// Implement Send + Sync as required by the SerialPort trait.
// Safe because:
// - All hardware access uses volatile operations
// - The UART peripheral is a singleton at a fixed MMIO address
// - Multiple cores/contexts can safely access the same UART registers
unsafe impl Send for Uart16550a {}
unsafe impl Sync for Uart16550a {}
