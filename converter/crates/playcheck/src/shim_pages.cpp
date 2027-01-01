// The pages a disc shows before its opening film, for Rust: their steps and their drawing (runtime/core/pages.h).
#include "pages.h"

static_assert(sizeof(Pages) <= 128);

extern "C" {
void page_start(Pages *p, const StyleHeader *style) { pages_start(*p, style); }
bool page_step(Pages *p, bool down, float seconds) { return pages_step(*p, down, seconds); }
bool page_on(const Pages *p) { return pages_on(*p); }
uint32_t page_at(const Pages *p) { return p->at; }
float page_light(const Pages *p) { return pages_light(*p); }
void page_draw(const Pages *p, const StyleHeader *style, Quads *q) { pages_draw(*p, *style, *q); }
}
