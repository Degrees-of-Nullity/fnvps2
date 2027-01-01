#include "iso_dir.h"

#include <string.h>

namespace {

bool read_both16(const uint8_t *p, uint16_t &out) {
    const uint16_t le = uint16_t(uint16_t(p[0]) | (uint16_t(p[1]) << 8));
    const uint16_t be = uint16_t((uint16_t(p[2]) << 8) | uint16_t(p[3]));
    if (le != be) return false;
    out = le;
    return true;
}

bool read_both32(const uint8_t *p, uint32_t &out) {
    const uint32_t le = uint32_t(p[0]) | (uint32_t(p[1]) << 8) | (uint32_t(p[2]) << 16) | (uint32_t(p[3]) << 24);
    const uint32_t be = (uint32_t(p[4]) << 24) | (uint32_t(p[5]) << 16) | (uint32_t(p[6]) << 8) | uint32_t(p[7]);
    if (le != be) return false;
    out = le;
    return true;
}

bool name_matches(const uint8_t *raw, uint8_t raw_len, const char *want, uint32_t want_len) {
    uint32_t len = raw_len;
    if (len >= 2 && raw[len - 2] == ';' && raw[len - 1] == '1') len -= 2;
    if (len == want_len && memcmp(raw, want, want_len) == 0) return true;
    // ISO 9660 stores a trailing dot for names without an extension.
    if (len == want_len + 1 && raw[want_len] == '.' && memchr(want, '.', want_len) == nullptr &&
        memcmp(raw, want, want_len) == 0) {
        return true;
    }
    return false;
}

} // namespace

bool iso_pvd_root(const uint8_t *sector16, uint32_t bytes, uint32_t &root_lba, uint32_t &root_size) {
    if (!sector16 || bytes < ISO_SECTOR) return false;
    // Check bytes inline so kiln.elf .rodata does not trigger package.py's ISO PVD signature scan.
    if (sector16[0] != 1 || sector16[1] != 'C' || sector16[2] != 'D' || sector16[3] != '0' ||
        sector16[4] != '0' || sector16[5] != '1' || sector16[6] != 1) return false;
    uint16_t block_size = 0;
    if (!read_both16(sector16 + 128, block_size) || block_size != ISO_SECTOR) return false;
    if (sector16[156] < 34) return false;
    uint32_t lba = 0, size = 0;
    if (!read_both32(sector16 + 158, lba) || !read_both32(sector16 + 166, size)) return false;
    if (lba == 0 || lba == 0xffffffffu) return false;
    if (size < ISO_SECTOR || size > 2u * ISO_SECTOR || (size % ISO_SECTOR) != 0) return false;
    root_lba = lba;
    root_size = size;
    return true;
}

bool iso_dir_find(const uint8_t *sector, uint32_t sector_bytes, const char *name, uint32_t &lba, uint32_t &size) {
    if (!sector || !name || !name[0] || sector_bytes == 0 || sector_bytes > ISO_SECTOR) return false;
    const uint32_t want_len = uint32_t(strlen(name));
    uint32_t pos = 0;
    while (pos < sector_bytes) {
        const uint8_t len = sector[pos];
        if (len == 0) break;
        if (len < 34 || pos + len > sector_bytes) return false;
        const uint8_t *rec = sector + pos;
        const uint8_t name_len = rec[32];
        if (33u + name_len > len) return false;
        const uint8_t flags = rec[25];
        if ((flags & 2u) == 0 && (flags & 0x80u) == 0) {
            uint32_t rec_lba = 0, rec_size = 0;
            if (!read_both32(rec + 2, rec_lba) || !read_both32(rec + 10, rec_size)) return false;
            if (name_matches(rec + 33, name_len, name, want_len)) {
                lba = rec_lba;
                size = rec_size;
                return true;
            }
        }
        pos += len;
    }
    return false;
}
