// Plain C names for the tests of the pages a disc shows before its opening film: what style.cpp checks of them, and pages.cpp.
#include "pages.h"

#include <string.h>
#if defined(__unix__) || defined(__APPLE__)
#include <sys/mman.h>
#include <unistd.h>
#if !defined(MAP_ANONYMOUS) && defined(MAP_ANON)
#define MAP_ANONYMOUS MAP_ANON // by its other name, where it has no first one
#endif
#endif

static_assert(sizeof(Pages) <= 128);

extern "C" {
// The time and the words of a page; null when there is no such page. `part`: 0 the large sentence, 1 the small one.
const char *law_style_page(const StyleHeader *s, uint32_t which, uint32_t part, uint32_t *tenths) {
    if (which >= s->pages) return nullptr;
    const StylePage &a = style_page(s, which);
    *tenths = a.tenths;
    return style_words(s, part ? a.small : a.large);
}
void law_pages_start(Pages *p, const StyleHeader *s) { pages_start(*p, s); }
bool law_pages_step(Pages *p, bool down, float seconds) { return pages_step(*p, down, seconds); }
bool law_pages_on(const Pages *p) { return pages_on(*p); }
uint32_t law_pages_at(const Pages *p) { return p->at; }
float law_pages_light(const Pages *p) { return pages_light(*p); }
bool law_style_title_is_null(const StyleHeader *s) { return style_title(s) == nullptr; }
const char *law_style_aim_name(const StyleHeader *s) { return style_aim_name(s); }

// `style_check` over the first `kept` bytes of a file, copied to where the byte behind them cannot be read: as what the console keeps once the
// sheet is in the graphics memory, where what lies behind is nobody's. The check reads nothing there; were it to, the test dies by a fault.
// Where pages cannot be taken from a reading (Windows), it is the check itself, over the whole file.
const char *law_style_check_kept(const uint8_t *file, uint32_t kept, uint32_t size) {
#if defined(__unix__) || defined(__APPLE__)
    const size_t page = static_cast<size_t>(sysconf(_SC_PAGESIZE)), pages = (static_cast<size_t>(kept) + page - 1) / page;
    uint8_t *const room = static_cast<uint8_t *>(mmap(nullptr, (pages + 1) * page, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0));
    if (room == MAP_FAILED || kept % 16 != 0) {
        if (room != MAP_FAILED) munmap(room, (pages + 1) * page);
        return "style: the test could not lay the file out";
    }
    mprotect(room + pages * page, page, PROT_NONE);
    uint8_t *const at = room + pages * page - kept; // on 16, as a file is
    memcpy(at, file, kept);
    const char *found = style_check(reinterpret_cast<const StyleHeader *>(at), size);
    munmap(room, (pages + 1) * page);
    return found;
#else
    (void)kept;
    return style_check(reinterpret_cast<const StyleHeader *>(file), size);
#endif
}
}
