// What makes people look alive: the mouth moves with the line, eyes close for a moment, heads turn. Only the picture shows it: the
// story, plans, fights and shots know nothing of it, and it takes no random number of theirs.
#pragma once
#include "acts.h"
#include "chain.h"
#include "head.h"
#include "story.h"

namespace play {

struct Game;
struct Walker;

constexpr float LOOK_NEAR = 350.0f, LOOK_KEEP = 440.0f;            // from there on somebody looks at the player, and until there
constexpr float LOOK_AHEAD = 1.74532925f, LOOK_ROUND = 2.0943951f; // so far to the side they notice, and lose, them
constexpr float BLINK_NEAR = 700.0f;                               // from the camera

// A movement of the upper body, laid over the animation.
struct Gesture {
    uint8_t act;   // from 1; 0: none, or it fades
    uint8_t shown; // the act that `now` was made of
    float time;    // since the act began
    float weight;  // 0 to 1: how much of the body it has
    float mix;     // 0 to 1: from `held` to the act
    float held[ACT_BONES][4], now[ACT_BONES][4];
};
struct Living {
    story::Form who;
    bool looks;     // at the player, who came near
    float waited;   // seconds since `gaze` was moved on: who is not on the screen turns no head
    Gaze gaze;
    Gesture gesture;
};
struct Life {
    Living list[PEOPLE];
    const ActsHeader *acts; // null: there are none
    story::Form speaks;     // whose mouth Game::mouth is
    uint32_t clip;          // what they say
    float since;            // since the line was chosen
    bool begun;             // it is heard
    uint8_t count;          // acts of this line
    uint32_t clock;     // milliseconds
};

// How far the eyes of the person with this number are shut at that moment, 0 to 1.
float life_blink(uint32_t clock, uint32_t number);
// After everybody has moved and the story has spoken.
void life_step(Game &, float seconds);
// For who is on the screen: moves the pose on and says what the face does. Once in a picture.
void life_show(Game &, uint32_t place, Joint *pose, Actor &);

} // namespace play
