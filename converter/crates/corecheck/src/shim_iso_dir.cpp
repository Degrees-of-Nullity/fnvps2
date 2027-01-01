#include "iso_dir.h"

extern "C" {

bool core_iso_pvd_root(const uint8_t *sector16, uint32_t bytes, uint32_t *root_lba, uint32_t *root_size) {
    return iso_pvd_root(sector16, bytes, *root_lba, *root_size);
}

bool core_iso_dir_find(const uint8_t *sector, uint32_t sector_bytes, const char *name, uint32_t *lba, uint32_t *size) {
    return iso_dir_find(sector, sector_bytes, name, *lba, *size);
}

} // extern "C"
