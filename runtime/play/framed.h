// How the page of aimed fire and its shots are seen (docs/invariants.md, 23.19 and 23.22 on): where the camera stands, and how near its lens brings
// them. It only looks. When a shot leaves and how fast the world goes is decided in aiming.cpp, whether or not a camera finds a place.
#pragma once
#include "people.h"

namespace play {

struct Framed {
    enum How : uint8_t { LEAVES, HITS, LAST } how; // LEAVES: over the shoulder, or from the eyes
    bool beside;     // the camera stands at `eye`; otherwise it is where the player's eyes are, with the lens
    uint8_t place;   // in People::list
    uint8_t tries;   // HITS, LAST: so many ways to stand beside them are still to be tried, one in a picture
    story::Form who;
    float eye[3];
    float struck[3]; // where it hit
    float at[3], tall; // where they stood last, for they may be gone
    float since, sinks; // seconds of the world: since the shot; since they began to fall after the last one
};
constexpr float LENS = 4.0f; // Camera::closer at most: five times as near

// The next shot is to leave.
void framed_leaves(Framed &);
// A shot has left for this point of them. While one still sees it leave, a place beside them is looked for from which one sees it hit. `last`: it was the last one, or has killed them.
void framed_hits(Game &, const Walker &, const float at[3], bool last);
void framed_step(Game &, float seconds);
// Whether the picture is the one of the hit by now; for a moment one still sees the shot leave.
bool framed_hit(const Game &);
// While the queue plays: turns the camera of this picture to what is to be seen. The eye is already where `behind` has it.
void framed_view(const Game &, Camera &);
// While one chooses: up to who is chosen, or the lens.
void framed_page(const Game &, Camera &);
// The feet under a camera, or what comes nearest to that: from there it is known what is seen.
float framed_floor(const Game &);

} // namespace play
