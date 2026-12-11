//! Shared BL808 boot-ROM support for the E902 / E907 / C906 board crates.
//!
//! The three BL808 cores differ in ISA, memory map and interrupt controller,
//! but they all boot the same way: the boot ROM reads a 352-byte
//! [`bootheader::BootHeader`] from flash and refuses to load an image without
//! one. That header lives here so the boards cannot drift apart.
//!
//! The definitions are derived from the Bouffalo SDK
//! (`bsp/board/bl808dk/fw_header.h`) and checked against the C struct layout.

#![no_std]
#![deny(missing_docs)]

pub mod bootheader;

pub use bootheader::{
    boot_header, seal_header, BootHeader, BOOTHEADER_SIZE, FW_HASH_OFFSET, FW_LENGTH_OFFSET,
};
