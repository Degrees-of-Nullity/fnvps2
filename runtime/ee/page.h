// Console glue for LOADS.DAT: keeps only the <= 2 KiB head and selector while playing.
#pragma once
#include "loads.h"
#include "style.h"
#include <tamtypes.h>

// Reads and validates LOADS.DAT's head at startup. Missing or bad head falls back cleanly (law 25.3).
bool page_open();
bool page_ready();
// Returns sector span of optional WMAP v1 tail in LOADS.DAT v2 (false when absent or invalid).
bool page_map_span(uint32_t *out_file_sector, uint32_t *out_map_sector, uint32_t *out_map_bytes);

// Prepares a loading page for destination (`interior_form`, or `world_form` + grid cell):
// reads one block into `region`, uploads to VRAM after `lay_out()`, resets `region` again.
// Returns true if the page is active in VRAM and registered on disc_meanwhile_also.
bool page_prepare(const StyleHeader &style, uint32_t interior_form, uint32_t world_form, int32_t gx, int32_t gy);

// Draws one frame immediately (used right before entering the disc read).
void page_draw_now();

// Stops disc_meanwhile_also drawing, waits for the last frame of the page (renderer_wait),
// and releases the temporary DMA chain reservation before the new place's textures upload (law 25.2).
void page_finish();
