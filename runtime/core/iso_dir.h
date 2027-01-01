// Minimal checked ISO9660 root directory reader for two-sector PS2 discs (law 52.1, #184.1).
// Platform-free: also compiled on PC by corecheck.
#pragma once
#include <stdint.h>

constexpr uint32_t ISO_SECTOR = 2048;

// Validates PVD sector 16 (`\x01CD001\x01`, block size 2048 both-endian, root LBA/size both-endian,
// 2048 <= root_size <= 4096, multiple of 2048). Returns true on valid PVD.
bool iso_pvd_root(const uint8_t *sector16, uint32_t bytes, uint32_t &root_lba, uint32_t &root_size);

// Scans one ISO9660 directory sector for a regular single-extent file matching `name` (ignoring `;1`).
// Rejects lying record/name lengths and LE!=BE mismatches; skips directories and multi-extent entries.
bool iso_dir_find(const uint8_t *sector, uint32_t sector_bytes, const char *name, uint32_t &lba, uint32_t &size);
