//! Lock-free single-producer/single-consumer byte ring for interrupt-fed input.
//!
//! A console RX interrupt handler pushes the bytes it drains from the UART
//! ([`RxRing::push`]) and the shell's polling loop pops them ([`RxRing::pop`]).
//!
//! # Why no lock
//!
//! The producer runs in interrupt context on the same hart as the consumer. If
//! the interrupt fires while the consumer holds a spin lock, the handler spins
//! on a lock whose owner cannot run until the handler returns: the core
//! deadlocks. This ring has no lock. It only uses atomic loads and stores (no
//! read-modify-write), so it also works on cores without the A extension such
//! as RV32E, and it needs no `unsafe`.
//!
//! # Contract
//!
//! At most one context may call [`RxRing::push`] and at most one (different)
//! context may call [`RxRing::pop`] / [`RxRing::is_empty`]. The type system
//! does not enforce this.

use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

/// Fixed-capacity SPSC byte ring. `N` must be a power of two.
pub struct RxRing<const N: usize> {
    data: [AtomicU8; N],
    /// Free-running read position; only the consumer stores to it.
    head: AtomicUsize,
    /// Free-running write position; only the producer stores to it.
    tail: AtomicUsize,
}

impl<const N: usize> RxRing<N> {
    /// Compile-time check that `N` is a power of two: positions are free
    /// running and reduced with a mask, which stays consistent across the
    /// `usize` wrap-around only for power-of-two capacities.
    const CAPACITY_OK: () = assert!(
        N.is_power_of_two(),
        "RxRing capacity must be a power of two"
    );

    const MASK: usize = N - 1;

    /// Creates an empty ring.
    pub const fn new() -> Self {
        let () = Self::CAPACITY_OK;
        Self {
            data: [const { AtomicU8::new(0) }; N],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// Maximum number of bytes the ring can hold.
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Returns `true` if there is nothing to [`pop`](Self::pop) right now.
    ///
    /// Consumer side only.
    pub fn is_empty(&self) -> bool {
        self.head.load(Ordering::Relaxed) == self.tail.load(Ordering::Acquire)
    }

    /// Appends `byte`. Returns `false` and drops `byte` if the ring is full.
    ///
    /// Producer side only.
    pub fn push(&self, byte: u8) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        // Acquire pairs with the consumer's Release store of `head`: the slot
        // we are about to overwrite has been fully read.
        let head = self.head.load(Ordering::Acquire);
        if tail.wrapping_sub(head) >= N {
            return false;
        }
        self.data[tail & Self::MASK].store(byte, Ordering::Relaxed);
        // Release publishes the data store above to the consumer.
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }

    /// Removes and returns the oldest byte, if any.
    ///
    /// Consumer side only.
    pub fn pop(&self) -> Option<u8> {
        let head = self.head.load(Ordering::Relaxed);
        // Acquire pairs with the producer's Release store of `tail`.
        let tail = self.tail.load(Ordering::Acquire);
        if head == tail {
            return None;
        }
        let byte = self.data[head & Self::MASK].load(Ordering::Relaxed);
        // Release hands the slot back to the producer.
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(byte)
    }
}

impl<const N: usize> Default for RxRing<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn starts_empty() {
        let ring = RxRing::<8>::new();
        assert!(ring.is_empty());
        assert_eq!(ring.pop(), None);
        assert_eq!(ring.capacity(), 8);
    }

    #[test]
    fn is_fifo() {
        let ring = RxRing::<8>::new();
        for byte in [1, 2, 3] {
            assert!(ring.push(byte));
        }
        assert!(!ring.is_empty());
        assert_eq!(ring.pop(), Some(1));
        assert_eq!(ring.pop(), Some(2));
        assert_eq!(ring.pop(), Some(3));
        assert_eq!(ring.pop(), None);
        assert!(ring.is_empty());
    }

    #[test]
    fn full_ring_drops_the_newest_byte_and_keeps_the_rest() {
        let ring = RxRing::<4>::new();
        for byte in 0..4 {
            assert!(ring.push(byte));
        }
        assert!(!ring.push(99), "fifth byte must be rejected");
        for byte in 0..4 {
            assert_eq!(ring.pop(), Some(byte));
        }
        assert_eq!(ring.pop(), None);
        // Space is usable again after draining.
        assert!(ring.push(7));
        assert_eq!(ring.pop(), Some(7));
    }

    #[test]
    fn wraps_around_the_buffer_many_times() {
        let ring = RxRing::<4>::new();
        let mut next_in = 0u8;
        let mut next_out = 0u8;
        for _ in 0..1000 {
            // Keep between 1 and 3 bytes in flight so indices keep wrapping.
            for _ in 0..3 {
                assert!(ring.push(next_in));
                next_in = next_in.wrapping_add(1);
            }
            for _ in 0..3 {
                assert_eq!(ring.pop(), Some(next_out));
                next_out = next_out.wrapping_add(1);
            }
        }
        assert!(ring.is_empty());
    }

    #[test]
    fn positions_may_wrap_past_usize_max() {
        let ring = RxRing::<4>::new();
        let start = usize::MAX - 2;
        ring.head.store(start, Ordering::Relaxed);
        ring.tail.store(start, Ordering::Relaxed);

        // Fill across the usize wrap, hit "full", then drain in order.
        for byte in 10..14 {
            assert!(ring.push(byte));
        }
        assert!(!ring.push(99));
        for byte in 10..14 {
            assert_eq!(ring.pop(), Some(byte));
        }
        assert_eq!(ring.pop(), None);
        assert!(ring.tail.load(Ordering::Relaxed) < 4, "tail wrapped to 0..");
    }

    /// A producer thread plays the interrupt handler, the test thread plays the
    /// shell: every byte must arrive exactly once and in order.
    #[test]
    fn concurrent_producer_and_consumer_keep_order() {
        const TOTAL: usize = 200_000;
        let ring = RxRing::<16>::new();
        let deadline = Instant::now() + Duration::from_secs(30);

        std::thread::scope(|scope| {
            scope.spawn(|| {
                for i in 0..TOTAL {
                    let byte = (i % 251) as u8;
                    while !ring.push(byte) {
                        assert!(Instant::now() < deadline, "producer stuck");
                        std::thread::yield_now();
                    }
                }
            });

            let mut received = 0;
            while received < TOTAL {
                match ring.pop() {
                    Some(byte) => {
                        assert_eq!(byte, (received % 251) as u8, "byte {received} out of order");
                        received += 1;
                    }
                    None => {
                        assert!(Instant::now() < deadline, "consumer starved at {received}");
                        std::thread::yield_now();
                    }
                }
            }
        });

        assert!(ring.is_empty());
    }
}
