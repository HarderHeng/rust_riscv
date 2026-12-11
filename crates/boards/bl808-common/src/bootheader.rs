//! BL808 boot ROM image header (`bootheader_t`) definition.
//!
//! The BL808 boot ROM only loads an image whose flash contents start with a
//! 352-byte boot header. Without it the image is rejected before any of our
//! code runs, which is why every board image must embed one.
//!
//! The layout mirrors `struct bootheader_t` from the Bouffalo SDK
//! (`bsp/board/bl808dk/fw_header.h`) and was verified against a C compiler:
//!
//! | Offset | Field                                    |
//! |--------|------------------------------------------|
//! | 0      | `magiccode` = `0x504e4642` ("BFNP")      |
//! | 4      | `rivison`                                |
//! | 8      | `flash_cfg` (magic + 84-byte cfg + crc)  |
//! | 100    | `clk_cfg` (magic + 20-byte cfg + crc)    |
//! | 128    | `basic_cfg` (48 bytes)                   |
//! | 176    | `cpu_cfg[3]` (3 x 24 bytes)              |
//! | 248    | partition / flashcfg table pointers      |
//! | 348    | `crc32` over bytes 0..348                |
//!
//! The CRC32 fields use the standard (zlib) polynomial over these ranges:
//!
//! | Field                    | Bytes covered |
//! |--------------------------|---------------|
//! | `flash_cfg.crc32` @96    | 12..96        |
//! | `clk_cfg.crc32` @124     | 104..124      |
//! | `bootheader.crc32` @348  | 0..348        |
//!
//! `basic_cfg` carries `crc_ignore` / `hash_ignore`, which lets an unsigned
//! development image skip body-hash verification. The header CRCs are still
//! required and are filled in by `scripts/bl808_pack_image.py` once the image
//! body length is known.

/// Magic code expected by the boot ROM at offset 0: ASCII `"BFNP"`.
pub const BOOTHEADER_MAGIC: u32 = 0x504e_4642;
/// Magic code of the embedded SPI flash configuration block: `"FCFG"`.
pub const FLASH_CFG_MAGIC: u32 = 0x4746_4346;
/// Magic code of the embedded clock configuration block: `"PCFG"`.
pub const CLK_CFG_MAGIC: u32 = 0x4746_4350;
/// Header revision written by the SDK (`fw_header.c`).
pub const BOOTHEADER_REVISION: u32 = 0x0000_0001;

/// Total size of the boot header in bytes.
pub const BOOTHEADER_SIZE: usize = 352;
/// Byte offset of `basic_cfg.img_len_cnt` inside the header.
pub const FW_LENGTH_OFFSET: usize = 140;
/// Byte offset of `basic_cfg.hash` inside the header.
pub const FW_HASH_OFFSET: usize = 144;
/// Byte offset of the trailing header CRC32.
pub const HEADER_CRC_OFFSET: usize = 348;
/// Byte offset of `flash_cfg.crc32`.
pub const FLASH_CFG_CRC_OFFSET: usize = 96;
/// Byte offset of `clk_cfg.crc32`.
pub const CLK_CFG_CRC_OFFSET: usize = 124;

/// SPI flash configuration block (`spi_flash_cfg_t`, 84 bytes).
///
/// The values are the SDK defaults for the BL808 DK board. They describe the
/// attached SPI NOR flash; a board with a different flash part must override
/// them.
#[repr(C, align(4))]
#[derive(Copy, Clone)]
pub struct SpiFlashCfg {
    /// Serial flash interface mode (bit0-3: IF mode, bit4: unwrap).
    pub io_mode: u8,
    /// Continuous read mode support.
    pub c_read_support: u8,
    /// SPI clock delay (bit0-3: delay, bit4-6: pad delay).
    pub clk_delay: u8,
    /// SPI clock phase invert.
    pub clk_invert: u8,
    /// Flash enable reset command.
    pub reset_en_cmd: u8,
    /// Flash reset command.
    pub reset_cmd: u8,
    /// Flash reset continuous read command.
    pub reset_cread_cmd: u8,
    /// Flash reset continuous read command size.
    pub reset_cread_cmd_size: u8,
    /// JEDEC ID command.
    pub jedec_id_cmd: u8,
    /// JEDEC ID command dummy clock.
    pub jedec_id_cmd_dmy_clk: u8,
    /// Enter 32-bit address command.
    pub enter_32bits_addr_cmd: u8,
    /// Exit 32-bit address command.
    pub exit_32bits_addr_cmd: u8,
    /// Sector size in KiB.
    pub sector_size: u8,
    /// Manufacturer ID.
    pub mid: u8,
    /// Page size in bytes.
    pub page_size: u16,
    /// Chip erase command.
    pub chip_erase_cmd: u8,
    /// Sector erase command.
    pub sector_erase_cmd: u8,
    /// 32 KiB block erase command.
    pub blk32_erase_cmd: u8,
    /// 64 KiB block erase command.
    pub blk64_erase_cmd: u8,
    /// Write enable command.
    pub write_enable_cmd: u8,
    /// Page program command.
    pub page_program_cmd: u8,
    /// QIO page program command.
    pub qpage_program_cmd: u8,
    /// QIO page program address mode.
    pub qpp_addr_mode: u8,
    /// Fast read command.
    pub fast_read_cmd: u8,
    /// Fast read dummy clock.
    pub fr_dmy_clk: u8,
    /// QPI fast read command.
    pub qpi_fast_read_cmd: u8,
    /// QPI fast read dummy clock.
    pub qpi_fr_dmy_clk: u8,
    /// Fast read dual output command.
    pub fast_read_do_cmd: u8,
    /// Fast read dual output dummy clock.
    pub fr_do_dmy_clk: u8,
    /// Fast read dual I/O command.
    pub fast_read_dio_cmd: u8,
    /// Fast read dual I/O dummy clock.
    pub fr_dio_dmy_clk: u8,
    /// Fast read quad output command.
    pub fast_read_qo_cmd: u8,
    /// Fast read quad output dummy clock.
    pub fr_qo_dmy_clk: u8,
    /// Fast read quad I/O command.
    pub fast_read_qio_cmd: u8,
    /// Fast read quad I/O dummy clock.
    pub fr_qio_dmy_clk: u8,
    /// QPI fast read quad I/O command.
    pub qpi_fast_read_qio_cmd: u8,
    /// QPI fast read quad I/O dummy clock.
    pub qpi_fr_qio_dmy_clk: u8,
    /// QPI page program command.
    pub qpi_page_program_cmd: u8,
    /// Enable write register command.
    pub write_vreg_enable_cmd: u8,
    /// Write enable register index.
    pub wr_enable_index: u8,
    /// Quad mode enable register index.
    pub qe_index: u8,
    /// Busy status register index.
    pub busy_index: u8,
    /// Write enable bit position.
    pub wr_enable_bit: u8,
    /// Quad enable bit position.
    pub qe_bit: u8,
    /// Busy status bit position.
    pub busy_bit: u8,
    /// Register length of write enable.
    pub wr_enable_write_reg_len: u8,
    /// Register length of write enable status.
    pub wr_enable_read_reg_len: u8,
    /// Register length of quad enable.
    pub qe_write_reg_len: u8,
    /// Register length of quad enable status.
    pub qe_read_reg_len: u8,
    /// Release power down command.
    pub release_power_down: u8,
    /// Register length of busy status.
    pub busy_read_reg_len: u8,
    /// Read register command buffer.
    pub read_reg_cmd: [u8; 4],
    /// Write register command buffer.
    pub write_reg_cmd: [u8; 4],
    /// Enter QPI command.
    pub enter_qpi: u8,
    /// Exit QPI command.
    pub exit_qpi: u8,
    /// Config data for continuous read mode.
    pub c_read_mode: u8,
    /// Config data to exit continuous read mode.
    pub c_r_exit: u8,
    /// Enable burst wrap command.
    pub burst_wrap_cmd: u8,
    /// Enable burst wrap dummy clock.
    pub burst_wrap_cmd_dmy_clk: u8,
    /// Data and address mode for the burst wrap command.
    pub burst_wrap_data_mode: u8,
    /// Data to enable burst wrap.
    pub burst_wrap_data: u8,
    /// Disable burst wrap command.
    pub de_burst_wrap_cmd: u8,
    /// Disable burst wrap dummy clock.
    pub de_burst_wrap_cmd_dmy_clk: u8,
    /// Data and address mode for the disable burst wrap command.
    pub de_burst_wrap_data_mode: u8,
    /// Data to disable burst wrap.
    pub de_burst_wrap_data: u8,
    /// 4 KiB erase time.
    pub time_esector: u16,
    /// 32 KiB erase time.
    pub time_e32k: u16,
    /// 64 KiB erase time.
    pub time_e64k: u16,
    /// Page program time.
    pub time_page_pgm: u16,
    /// Chip erase time in ms.
    pub time_ce: u16,
    /// Release power down delay for wake up.
    pub pd_delay: u8,
    /// QE set data.
    pub qe_data: u8,
}

/// Flash configuration block: magic + configuration + CRC32 (92 bytes).
#[repr(C, align(4))]
#[derive(Copy, Clone)]
pub struct BootFlashCfg {
    /// Block magic (`FLASH_CFG_MAGIC`).
    pub magiccode: u32,
    /// Flash configuration.
    pub cfg: SpiFlashCfg,
    /// CRC32 over the 84 configuration bytes (header offsets 12..96).
    pub crc32: u32,
}

/// System clock configuration (`sys_clk_cfg_t`, 20 bytes).
#[repr(C, align(4))]
#[derive(Copy, Clone)]
pub struct SysClkCfg {
    /// Crystal type (0: none, 1: 24M, 2: 32M, 3: 38.4M, 4: 40M, 5: 26M, 6: RC32M).
    pub xtal_type: u8,
    /// MCU clock source.
    pub mcu_clk: u8,
    /// MCU clock divider.
    pub mcu_clk_div: u8,
    /// MCU bus clock divider.
    pub mcu_bclk_div: u8,
    /// MCU peripheral bus clock divider.
    pub mcu_pbclk_div: u8,
    /// LP core divider.
    pub lp_div: u8,
    /// DSP clock source.
    pub dsp_clk: u8,
    /// DSP clock divider.
    pub dsp_clk_div: u8,
    /// DSP bus clock divider.
    pub dsp_bclk_div: u8,
    /// DSP peripheral bus clock source.
    pub dsp_pbclk: u8,
    /// DSP peripheral bus clock divider.
    pub dsp_pbclk_div: u8,
    /// EMI clock source.
    pub emi_clk: u8,
    /// EMI clock divider.
    pub emi_clk_div: u8,
    /// Flash clock type.
    pub flash_clk_type: u8,
    /// Flash clock divider.
    pub flash_clk_div: u8,
    /// Wi-Fi PLL power up.
    pub wifipll_pu: u8,
    /// Audio PLL power up.
    pub aupll_pu: u8,
    /// CPU PLL power up.
    pub cpupll_pu: u8,
    /// MIPI PLL power up.
    pub mipipll_pu: u8,
    /// UHS PLL power up.
    pub uhspll_pu: u8,
}

/// Clock configuration block: magic + configuration + CRC32 (28 bytes).
#[repr(C, align(4))]
#[derive(Copy, Clone)]
pub struct BootClkCfg {
    /// Block magic (`CLK_CFG_MAGIC`).
    pub magiccode: u32,
    /// Clock configuration.
    pub cfg: SysClkCfg,
    /// CRC32 over the 20 configuration bytes (header offsets 104..124).
    pub crc32: u32,
}

/// Basic image configuration (`boot_basic_cfg_t`, 48 bytes).
///
/// The first word is a C bit field; it is stored as a plain `u32` so the
/// layout does not depend on the compiler's bit-field allocation order. See
/// [`basic_cfg_bits`] for the field definitions.
#[repr(C, align(4))]
#[derive(Copy, Clone)]
pub struct BootBasicCfg {
    /// Packed bit field: sign/encrypt/key selection and verification flags.
    pub flags: u32,
    /// Flash controller offset of the group image.
    pub group_image_offset: u32,
    /// AES region length.
    pub aes_region_len: u32,
    /// Image length or segment count, patched by the image packer.
    pub img_len_cnt: u32,
    /// SHA-256 hash of the image, patched by the image packer.
    pub hash: [u32; 8],
}

/// Builds the `basic_cfg` flags word for an unsigned development image.
///
/// Mirrors the SDK defaults (`fw_header.c`) with `crc_ignore` and
/// `hash_ignore` set, so the boot ROM loads an image whose body hash was not
/// computed. The header CRCs are still required and are filled in by the
/// packer.
pub const fn basic_cfg_bits() -> u32 {
    // Bit layout (LSB first):
    //   [1:0]   sign_type          = 0
    //   [3:2]   encrypt_type       = 0
    //   [5:4]   key_sel            = 0
    //   [6]     xts_mode           = 0
    //   [7]     aes_region_lock    = 0
    //   [8]     no_segment         = 1
    //   [9]     rsvd_0             = 0
    //   [10]    rsvd_1             = 0
    //   [14:11] cpu_master_id      = 0
    //   [15]    notload_in_bootrom = 0
    //   [16]    crc_ignore         = 1
    //   [17]    hash_ignore        = 1
    //   [18]    power_on_mm        = 1
    //   [21:19] em_sel             = 1
    //   [22]    cmds_en            = 1
    //   [24:23] cmds_wrap_mode     = 1
    //   [28:25] cmds_wrap_len      = 9
    //   [29]    icache_invalid     = 1
    //   [30]    dcache_invalid     = 1
    //   [31]    rsvd_3             = 0
    (1 << 8) // no_segment
        | (1 << 16) // crc_ignore
        | (1 << 17) // hash_ignore
        | (1 << 18) // power_on_mm
        | (1 << 19) // em_sel = 1
        | (1 << 22) // cmds_en
        | (1 << 23) // cmds_wrap_mode = 1
        | (9 << 25) // cmds_wrap_len = 9 (4096 bytes)
        | (1 << 29) // icache_invalid
        | (1 << 30) // dcache_invalid
}

/// Per-CPU boot configuration (`boot_cpu_cfg_t`, 24 bytes).
#[repr(C, align(4))]
#[derive(Copy, Clone)]
pub struct BootCpuCfg {
    /// Enable configuration of this CPU.
    pub config_enable: u8,
    /// Halt this CPU.
    pub halt_cpu: u8,
    /// Cache settings bit field (bit0: enable, bit1: WA, bit2: WB, bit3: WT,
    /// bit4-7: way disable).
    pub cache_cfg: u8,
    /// Reserved.
    pub rsvd: u8,
    /// Cache range high.
    pub cache_range_h: u32,
    /// Cache range low.
    pub cache_range_l: u32,
    /// Image address offset.
    pub image_address_offset: u32,
    /// Reserved (the SDK stores the XIP base here).
    pub rsvd0: u32,
    /// Initial stack pointer value (0 = the image's own `_start` sets it).
    pub msp_val: u32,
}

/// Complete BL808 boot header (`bootheader_t`, 352 bytes).
#[repr(C, align(4))]
#[derive(Copy, Clone)]
pub struct BootHeader {
    /// Magic code (`BOOTHEADER_MAGIC`).
    pub magiccode: u32,
    /// Header revision.
    pub rivison: u32,
    /// SPI flash configuration block.
    pub flash_cfg: BootFlashCfg,
    /// Clock configuration block.
    pub clk_cfg: BootClkCfg,
    /// Basic image configuration.
    pub basic_cfg: BootBasicCfg,
    /// Per-CPU configuration for the three cores.
    pub cpu_cfg: [BootCpuCfg; 3],
    /// Address of partition table 0 (reserved).
    pub boot2_pt_table_0_rsvd: u32,
    /// Address of partition table 1 (reserved).
    pub boot2_pt_table_1_rsvd: u32,
    /// Address of the flash configuration table list.
    pub flash_cfg_table_addr: u32,
    /// Length of the flash configuration table list.
    pub flash_cfg_table_len: u32,
    /// Reserved.
    pub rsvd0: [u32; 8],
    /// Reserved (the SDK stores boot hints here; see [`SDK_RSVD1_BOOT_HINTS`]).
    pub rsvd1: [u32; 8],
    /// Reserved.
    pub rsvd3: [u32; 5],
    /// CRC32 over header bytes 0..348.
    pub crc32: u32,
}

// Compile-time layout assertions against the SDK's C struct. These catch any
// accidental padding or field reordering before the image reaches hardware.
const _: () = {
    assert!(core::mem::size_of::<SpiFlashCfg>() == 84);
    assert!(core::mem::size_of::<BootFlashCfg>() == 92);
    assert!(core::mem::size_of::<SysClkCfg>() == 20);
    assert!(core::mem::size_of::<BootClkCfg>() == 28);
    assert!(core::mem::size_of::<BootBasicCfg>() == 48);
    assert!(core::mem::size_of::<BootCpuCfg>() == 24);
    assert!(core::mem::size_of::<BootHeader>() == BOOTHEADER_SIZE);
    assert!(core::mem::offset_of!(BootHeader, flash_cfg) == 8);
    assert!(core::mem::offset_of!(BootHeader, clk_cfg) == 100);
    assert!(core::mem::offset_of!(BootHeader, basic_cfg) == 128);
    assert!(
        core::mem::offset_of!(BootHeader, basic_cfg)
            + core::mem::offset_of!(BootBasicCfg, img_len_cnt)
            == FW_LENGTH_OFFSET
    );
    assert!(
        core::mem::offset_of!(BootHeader, basic_cfg) + core::mem::offset_of!(BootBasicCfg, hash)
            == FW_HASH_OFFSET
    );
    assert!(core::mem::offset_of!(BootHeader, cpu_cfg) == 176);
    assert!(core::mem::offset_of!(BootHeader, crc32) == HEADER_CRC_OFFSET);
    assert!(
        core::mem::offset_of!(BootHeader, flash_cfg) + core::mem::offset_of!(BootFlashCfg, crc32)
            == FLASH_CFG_CRC_OFFSET
    );
    assert!(
        core::mem::offset_of!(BootHeader, clk_cfg) + core::mem::offset_of!(BootClkCfg, crc32)
            == CLK_CFG_CRC_OFFSET
    );
};

/// SPI flash configuration for the BL808 DK board (SDK defaults).
pub const DK_SPI_FLASH_CFG: SpiFlashCfg = SpiFlashCfg {
    io_mode: 0x11,
    c_read_support: 0x00,
    clk_delay: 0x01,
    clk_invert: 0x01,
    reset_en_cmd: 0x66,
    reset_cmd: 0x99,
    reset_cread_cmd: 0xff,
    reset_cread_cmd_size: 0x03,
    jedec_id_cmd: 0x9f,
    jedec_id_cmd_dmy_clk: 0x00,
    enter_32bits_addr_cmd: 0xb7,
    exit_32bits_addr_cmd: 0xe9,
    sector_size: 0x04,
    mid: 0x00,
    page_size: 0x100,
    chip_erase_cmd: 0xc7,
    sector_erase_cmd: 0x20,
    blk32_erase_cmd: 0x52,
    blk64_erase_cmd: 0xd8,
    write_enable_cmd: 0x06,
    page_program_cmd: 0x02,
    qpage_program_cmd: 0x32,
    qpp_addr_mode: 0x00,
    fast_read_cmd: 0x0b,
    fr_dmy_clk: 0x01,
    qpi_fast_read_cmd: 0x0b,
    qpi_fr_dmy_clk: 0x01,
    fast_read_do_cmd: 0x3b,
    fr_do_dmy_clk: 0x01,
    fast_read_dio_cmd: 0xbb,
    fr_dio_dmy_clk: 0x00,
    fast_read_qo_cmd: 0x6b,
    fr_qo_dmy_clk: 0x01,
    fast_read_qio_cmd: 0xeb,
    fr_qio_dmy_clk: 0x02,
    qpi_fast_read_qio_cmd: 0xeb,
    qpi_fr_qio_dmy_clk: 0x02,
    qpi_page_program_cmd: 0x02,
    write_vreg_enable_cmd: 0x50,
    wr_enable_index: 0x00,
    qe_index: 0x01,
    busy_index: 0x00,
    wr_enable_bit: 0x01,
    qe_bit: 0x01,
    busy_bit: 0x00,
    wr_enable_write_reg_len: 0x02,
    wr_enable_read_reg_len: 0x01,
    qe_write_reg_len: 0x02,
    qe_read_reg_len: 0x01,
    release_power_down: 0xab,
    busy_read_reg_len: 0x01,
    read_reg_cmd: [0x05, 0x35, 0x00, 0x00],
    write_reg_cmd: [0x01, 0x01, 0x00, 0x00],
    enter_qpi: 0x38,
    exit_qpi: 0xff,
    c_read_mode: 0x20,
    c_r_exit: 0xf0,
    burst_wrap_cmd: 0x77,
    burst_wrap_cmd_dmy_clk: 0x03,
    burst_wrap_data_mode: 0x02,
    burst_wrap_data: 0x40,
    de_burst_wrap_cmd: 0x77,
    de_burst_wrap_cmd_dmy_clk: 0x03,
    de_burst_wrap_data_mode: 0x02,
    de_burst_wrap_data: 0xf0,
    time_esector: 300,
    time_e32k: 1200,
    time_e64k: 1200,
    time_page_pgm: 50,
    time_ce: 30000,
    pd_delay: 20,
    qe_data: 0,
};

/// Clock configuration for the BL808 DK board (SDK defaults, 40 MHz XTAL).
pub const DK_SYS_CLK_CFG: SysClkCfg = SysClkCfg {
    xtal_type: 0x07,
    mcu_clk: 0x04,
    mcu_clk_div: 0x00,
    mcu_bclk_div: 0x00,
    mcu_pbclk_div: 0x03,
    lp_div: 0x01,
    dsp_clk: 0x03,
    dsp_clk_div: 0x00,
    dsp_bclk_div: 0x01,
    dsp_pbclk: 0x02,
    dsp_pbclk_div: 0x00,
    emi_clk: 0x02,
    emi_clk_div: 0x01,
    flash_clk_type: 0x01,
    flash_clk_div: 0x00,
    wifipll_pu: 0x01,
    aupll_pu: 0x01,
    cpupll_pu: 0x01,
    mipipll_pu: 0x01,
    uhspll_pu: 0x01,
};

/// Boot hints the SDK writes into `rsvd1` (`fw_header.c`).
///
/// The image post-processing tool preserves these verbatim, so a header
/// without them differs from every SDK-produced image. Their meaning is not
/// documented in the SDK; they are reproduced exactly as the SDK sets them
/// rather than guessed at.
pub const SDK_RSVD1_BOOT_HINTS: [u32; 8] = [
    0x2000_0320,
    0x0000_0000,
    0x2000_F038,
    0x1800_0000,
    0,
    0,
    0,
    0,
];

/// An inactive per-CPU configuration entry.
const CPU_CFG_DISABLED: BootCpuCfg = BootCpuCfg {
    config_enable: 0,
    halt_cpu: 0,
    cache_cfg: 0,
    rsvd: 0,
    cache_range_h: 0,
    cache_range_l: 0,
    image_address_offset: 0,
    rsvd0: 0,
    msp_val: 0,
};

/// Builds a boot header for a single-core image.
///
/// The CRC fields and `img_len_cnt` are left zero; the image packer fills them
/// in once the image body is known.
///
/// # Arguments
/// * `cpu_index` - Index of the core this image runs on, matching `cpu_cfg[]`:
///   0 = M0 (E902), 1 = LP (E907), 2 = D0 (C906).
/// * `xip_base` - XIP base address of the image body.
/// * `group_image_offset` - Flash offset of the image body relative to the
///   header (`0x1000` for a standalone image, `0x2000` behind boot2).
pub const fn boot_header(cpu_index: usize, xip_base: u32, group_image_offset: u32) -> BootHeader {
    let mut cpu_cfg = [CPU_CFG_DISABLED; 3];
    cpu_cfg[cpu_index].config_enable = 1;
    cpu_cfg[cpu_index].rsvd0 = xip_base;

    BootHeader {
        magiccode: BOOTHEADER_MAGIC,
        rivison: BOOTHEADER_REVISION,
        flash_cfg: BootFlashCfg {
            magiccode: FLASH_CFG_MAGIC,
            cfg: DK_SPI_FLASH_CFG,
            crc32: 0,
        },
        clk_cfg: BootClkCfg {
            magiccode: CLK_CFG_MAGIC,
            cfg: DK_SYS_CLK_CFG,
            crc32: 0,
        },
        basic_cfg: BootBasicCfg {
            flags: basic_cfg_bits(),
            group_image_offset,
            aes_region_len: 0,
            img_len_cnt: 0,
            hash: [0; 8],
        },
        cpu_cfg,
        boot2_pt_table_0_rsvd: 0,
        boot2_pt_table_1_rsvd: 0,
        flash_cfg_table_addr: 0,
        flash_cfg_table_len: 0,
        rsvd0: [0; 8],
        rsvd1: SDK_RSVD1_BOOT_HINTS,
        rsvd3: [0; 5],
        crc32: 0,
    }
}

/// Standard CRC-32 (zlib / IEEE 802.3 polynomial, reflected).
///
/// Used by the early boot self-check so a running kernel can confirm its own
/// header survived packing and flashing without pulling in a CRC dependency.
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

/// Computes the three CRC fields of `header` in place.
///
/// Exposed so a host-side test or a future in-kernel repacker can produce a
/// header identical to the Python packer's output.
pub fn seal_header(header: &mut BootHeader) {
    // SAFETY: `header` is a valid, exclusively borrowed `BootHeader`; the
    // slices stay inside that 352-byte object.
    unsafe {
        let base = header as *mut BootHeader as *mut u8;
        let flash = core::slice::from_raw_parts(base.add(12), 84);
        header.flash_cfg.crc32 = crc32(flash);
        let clk = core::slice::from_raw_parts(base.add(104), 20);
        header.clk_cfg.crc32 = crc32(clk);
        let whole = core::slice::from_raw_parts(base, HEADER_CRC_OFFSET);
        header.crc32 = crc32(whole);
    }
}
