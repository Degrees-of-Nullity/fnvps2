// The player seen from behind: where the camera stands, and the player's own body. Who plays chooses it with a button
// (story::Player::behind). The game does the same in both views; only what lies under the cross differs, because it is another picture.
#pragma once
#include "input.h"
#include "people.h"

namespace play {

struct Behind {
    bool on;          // this picture is seen from there
    float far;        // from the player's head to the camera
    float eye[3];
    float turn, near; // on the page of looks: how far the player has turned the body, and how near they came to its face, 0 to 1
    Walker body;      // of the player; without a file nobody is there to be seen, and the picture is the one from the eyes
    uint8_t head_parts; // 0..=2 headgear parts loaded in Stage::head (#153b)
    uint8_t hides_hair; // non-zero when worn hat sets BMDT bit 1 (Hair)
};
constexpr float BEHIND_FAR = 108.0f, BEHIND_HIDES = 40.0f; // nearer than that the body is not drawn

// Where it would stand for who looks that way, `far` from the head at most; returns how far it is.
// How far a camera gets from there: the room, doors and other things in the way.
float behind_free(const Game &, const float from[3], const float dir[3], float reach);
float behind_from(const Game &, float yaw, float pitch, float far, float eye[3]);
// Where the camera stands now that everybody has moved. At once nearer when something comes between, slowly back again.
void behind_step(Game &, float seconds);
// The player's body goes, stands or sits as the player does.
void behind_body(Game &, float seconds);
// While the page of looks is up, the picture is of that body, from the front, in the part that the page leaves free; the room is not in it.
bool behind_front(const Game &);
Camera behind_mirror(const Game &);
// There the right stick turns the body and comes nearer.
void behind_turn(Game &, const Input &, float seconds);
// Puts it into the scene, if it may be on the screen, whose edges are `screen`.
void behind_show(const Game &, Scene &, const Plane *screen);

} // namespace play
