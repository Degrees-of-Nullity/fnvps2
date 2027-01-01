//! Law 47.1: GS VRAM budget for the title screen (`SHEET_TITLE` + `SHEET_LOGO`).
//! Proves that full `ROOM00` + actors/models/things/head leaves `< 146 KiB`,
//! while a `title_only` room load leaves `> 500 KiB` so both fit with wide margin.

use corecheck as _;

extern "C" {
    fn core_gs_blocks(width: u32, height: u32) -> u32;
    fn core_gs_palette_blocks() -> u32;
    fn core_gs_block_bytes() -> u32;
}

fn tex_kib(width: u32, height: u32) -> u32 {
    unsafe { (core_gs_blocks(width, height) + core_gs_palette_blocks()) * core_gs_block_bytes() / 1024 }
}

#[test]
fn title_vram_fits_without_cast() {
    let block_bytes = unsafe { core_gs_block_bytes() };
    assert_eq!(block_bytes, 256);

    let total_kib: u32 = 4096;
    // Two 512x448 PSM16 framebuffers + one 512x448 PSMZ16 depth buffer.
    let fb_depth_kib: u32 = 3 * 512 * 448 * 2 / 1024;
    assert_eq!(fb_depth_kib, 1344);

    let sheet_kib = tex_kib(512, 256);
    let shadow_kib = tex_kib(32, 32);
    let title_bg_kib = tex_kib(512, 256);
    let title_logo_kib = tex_kib(256, 64);

    assert_eq!(sheet_kib, 129);
    assert_eq!(shadow_kib, 2);
    assert_eq!(title_bg_kib, 129);
    assert_eq!(title_logo_kib, 17);

    let need_kib = title_bg_kib + title_logo_kib;
    assert_eq!(need_kib, 146);

    let available_kib = total_kib - fb_depth_kib - sheet_kib - shadow_kib;
    assert_eq!(available_kib, 2621);

    // Full ROOM00 (1,983 KiB) + models/things/head/actors (500+ KiB on full game discs) leaves < 146 KiB.
    let room00_kib: u32 = 1983;
    let cast_and_models_kib: u32 = 437 + 64; // > 437 KiB actors/things + models/head
    let left_full = available_kib - room00_kib - cast_and_models_kib;
    assert!(left_full < need_kib, "full load left {left_full} KiB, expected < {need_kib} KiB");

    // Title-only room load skips models, things, head, and bodies: leaves > 500 KiB.
    let left_title_only = available_kib - room00_kib;
    assert!(left_title_only > 500, "title-only left {left_title_only} KiB, expected > 500 KiB");
    assert_eq!(left_title_only, 638);
    assert!(left_title_only >= need_kib + 400, "margin too small: {} KiB", left_title_only - need_kib);

    // Even a room at the converter's ROOM_TEXTURES cap (2,148 KiB) fits both title sheets with > 300 KiB spare.
    let room_cap_kib: u32 = 4096 - 1344 - 133 - 71 - 400;
    assert_eq!(room_cap_kib, 2148);
    let left_cap = available_kib - room_cap_kib;
    assert!(left_cap >= need_kib + 300, "cap margin too small: {} KiB", left_cap - need_kib);
}
