//! Boot ROM image header for the BL808 D0 / C906 image.
//!
//! The header is emitted into the `.fw_header` section that the linker script
//! places in the 4 KiB below the XIP base, which is where the boot ROM looks
//! for it. `scripts/bl808_pack_image.py` fills in the CRC fields and the image
//! length once the image body is known.

use bl808_common::bootheader::{boot_header, BootHeader};

/// XIP base address of the image body (matches the `XIP` region in `linker.ld`).
pub const XIP_BASE: u32 = 0x5800_0000;

/// Flash offset of the image body relative to the header.
///
/// `0x1000` is the SDK default for a standalone image; it would be `0x2000`
/// when the image is loaded through boot2.
pub const GROUP_IMAGE_OFFSET: u32 = 0x1000;

/// Index of this core in the header's `cpu_cfg[]` array.
pub const CPU_INDEX: usize = 2;

/// The boot header linked into this image.
#[used]
#[link_section = ".fw_header"]
pub static FW_HEADER: BootHeader = boot_header(CPU_INDEX, XIP_BASE, GROUP_IMAGE_OFFSET);
