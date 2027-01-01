#pragma once
#include "room.h"

struct Player {
    float feet[3];
    float yaw, pitch;   // radians; yaw anticlockwise from +x
    float fall;         // units a second, downwards
    float eye_lag;      // smooths steps: added to the eye's height
    bool grounded;
    bool low;           // crouches: the body is only PLAYER_LOW high
    float sinks;        // 0 to 1: how far the eyes have gone down for that
    float drop, landed; // in the air: how far below its highest point; how deep the deepest fall was that has ended: whoever asks sets it back to 0
    bool spared;        // was put into the air: what it falls until it stands is not counted
};

constexpr float PLAYER_RADIUS = 18.0f, PLAYER_HEIGHT = 124.0f, PLAYER_EYE = 114.0f, PLAYER_STEP = 34.0f;
constexpr float PLAYER_LOW = 77.0f, PLAYER_LOW_EYE = 66.0f; // of who crouches: 0.62 of the height, as NVForever measured it
constexpr float PLAYER_SPEED = 230.0f, PLAYER_TURN = 2.4f, PLAYER_GRAVITY = 686.7f, PLAYER_JUMP = 61.6f; // how high: as measured in the game (the reference engine, physics.md 6.3)

struct Wish {
    float ahead, right;      // -1 to 1
    float turn_right, up;    // -1 to 1
};

void player_place(Player &p, const RoomHeader *room);
// Only turns and looks up and down.
void player_look(Player &p, const Wish &wish, float dt);
// Moves by one frame of dt seconds. Falling out of the room puts the player back at the start.
void player_move(Player &p, const RoomHeader *room, const Wish &wish, float dt);
// Moves it sideways by so much, as far as the walls let it, without turning it.
void player_push(Player &p, const RoomHeader *room, float x, float y);
// Leaves the ground for a jump, if it stands on any.
void player_jump(Player &p);
// Whether any floor lies below, however deep.
bool player_floor(const Player &p, const RoomHeader *room);
// Crouches, or stands up again. False: something above is in the way, and it stays as it was.
bool player_crouch(Player &p, const RoomHeader *room, bool low);
inline float player_height(const Player &p) { return p.low ? PLAYER_LOW : PLAYER_HEIGHT; }
void player_eye(const Player &p, float eye[3]);
