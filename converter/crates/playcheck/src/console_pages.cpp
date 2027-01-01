// A mould for the console's own lines of the pages. The build (build.rs) takes them from `runtime/ee/game.cpp`, from `if (want_pages) {`
// to the brace that closes it, writes them where the line with `@@` stands, and compiles the result: so they are compiled as they stand,
// which is not the console's compiling, nor its headers. What they ask of the console is faked here, except the pad, which is the console's
// own reading over the fake of its library (`shim_pad.cpp`), and its clock, which stands where it is told.
// The renderer makes a picture in a third of its time and shows it at the next start of a picture: 30 a second, 25 on PAL
// (`runtime/ee/renderer.h`); with `late`, every ninth is made so slowly that one start is missed. That it may go ahead (`Pace`, `turns.h`)
// and not wait at the beginning is not copied: it waits then in the drawing for the picture before, and a picture is seen two fields all the
// same. Nothing here tells the lines where the time goes. After LIMIT pictures the fakes give up, by throwing: lines that count the time
// where it does not go would never be done.
#include "chain.h"
#include "pad.h"
#include "pages.h"
#include "style.h"
#include "system.h"

#include <csetjmp>
#include <cstdint>

namespace {

constexpr uint32_t MOST = 1200, LIMIT = 8000; // pictures kept; after so many the fakes give up: four pages of a minute are 7,200
jmp_buf runaway;                                // jumped to instead of throwing: C++20 without exceptions

typedef struct Held { // as `Held` in console.rs
    uint32_t from;    // from this time on ...
    uint16_t buttons; // the pad holds these, as BUTTON_*
} Held;
typedef struct Picture { // as `Picture` in console.rs
    uint32_t at;    // the clock when the picture was asked for
    uint32_t quads; // how many quads lie over it: one is the black alone
    uint8_t cover;  // how much the letters cover: 0x80 is the whole light of the page
} Picture;
typedef struct Outcome { // as `Outcome` in console.rs
    uint32_t pictures, went_on;
    float step;
    int32_t wanted;
    const char *wrong; // what the fakes found wrong with the lines, or nothing
    uint32_t fell_through; // #218.1/.2: 1 when turn 0 reached the outer frame body (`if (want_film)` / draw) without `continue;`
} Outcome;

Scene scene; // the console has one; the lines empty its quads and fill them again
const Held *script;
uint32_t script_count, pictures, period, fell_through; // `period`: how long a picture is seen
Picture shown[MOST];
bool want_pages, late;
float dt; // not in the function below: what a longjmp comes back to may have lost what was written since
const char *wrong;

extern "C" void playing_pad_fake_open(int32_t on);
extern "C" void playing_pad_fake(int32_t lost, uint32_t buttons, int32_t lh, int32_t lv, int32_t rh, int32_t rv, uint32_t now);

// The pad and the clock as they are at `now`: the last of the script that began says what is held.
void clock_at(uint32_t now) {
    uint16_t held = 0;
    for (uint32_t i = 0; i < script_count; ++i)
        if (script[i].from <= now) held = script[i].buttons;
    playing_pad_fake(0, held, 128, 128, 128, 128, now);
}

} // namespace

// As runtime/ee/renderer.h and disc.h declare them.
void renderer_begin() {
    if (pictures > LIMIT) { wrong = "the lines asked for more than 8000 pictures: the clock goes where they do not count it"; longjmp(runaway, 1); }
    clock_at((cycles() / period + 1) * period); // waits until the picture is seen: at the next start of a picture
}

u32 renderer_draw(const Scene &made, FrameStats &) {
    if (pictures > LIMIT) { wrong = "the lines asked for more than 8000 pictures: the clock goes where they do not count it"; longjmp(runaway, 1); }
    if (made.quads.picture) wrong = "a picture of the menus was left in the scene: the lines empty its quads, and should leave no picture";
    if (pictures < MOST) {
        Picture p{cycles(), made.quads.count, 0};
        for (uint32_t i = 0; i < made.quads.count && i < MAX_QUADS; ++i) {
            const uint8_t cover = uint8_t(made.quads.list[i].color >> 24);
            if (made.quads.list[i].texture != PLAIN && cover > p.cover) p.cover = cover;
        }
        shown[pictures] = p;
    }
    ++pictures;
    clock_at(cycles() + (late && pictures % 9 == 0 ? period + period / 3 : period / 3)); // made; every ninth late one takes a picture longer
    return 2;
}

void disc_turn() {}

// What the lines make of a style, twice round the loop of the game: their pictures, when it went on from them, and what they left.
extern "C" Outcome playing_console_pages(const StyleHeader *of, int32_t wanted, const Held *told, uint32_t count, int32_t slowly, int32_t pal) {
    want_pages = wanted != 0, script = told, script_count = count, late = slowly != 0, pictures = 0, fell_through = 0, wrong = nullptr, dt = 0;
    scene.quads.count = 1, scene.quads.picture = &scene; // as the title's frame left them: a quad, and a picture of the menus
    period = EE_MHZ * 1000000 / (pal ? 25 : 30);
    const StyleHeader &style = *of; // the lines name it so
    const float field = pal ? 1.0f / 50.0f : 1.0f / 59.94f;
    playing_pad_fake_open(1);
    clock_at(0);
#ifdef _MSC_VER
#pragma warning(push)
#pragma warning(disable: 4611) // Pages and FrameStats are trivial PODs (no C++ destructors to unwind)
#endif
    if (setjmp(runaway) == 0) {
        for (uint32_t turn = 0; turn < 2; ++turn) {
// @@ the console's lines @@
            // #218.1/.2: reaching here means the pages block fell through to `if (want_film)` / frame body without `continue;`.
            if (turn == 0 && !wrong && !want_pages) ++fell_through;
        }
    } // what was asked for is told all the same
#ifdef _MSC_VER
#pragma warning(pop)
#endif
    return Outcome{pictures, cycles(), dt, want_pages, wrong, fell_through};
}

extern "C" void playing_console_picture(uint32_t which, Picture *out) { *out = which < MOST ? shown[which] : Picture{}; }
