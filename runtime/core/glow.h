// The light at a place, for whoever stands there and for things that move: out of the room's file, or the land's.
#pragma once
#include "skin.h"

struct Glow {
    const RoomLight *room = nullptr; // null: `even` everywhere
    const RoomSpot *spots = nullptr;
    RoomSpot even = {{128, 128, 128}, 255, {}, 0};
};
void glow_open(Glow &glow, const RoomHeader *room); // the room's file stays where it is
void glow_even(Glow &glow, const RoomSpot &spot);   // the same everywhere: outdoors

constexpr float CHEST = 60.0f; // above the feet: where people are lit
// What walls and ground throw back is not in the light of a room, and in a dark one people are to be seen: so much of the strong light comes
// to people from all sides, and all light on them is so much stronger, where their colours have room for it.
constexpr float BACK = 0.3f, BRIGHTER = 1.35f;
void light(const Glow &glow, const float feet[3], Lit &lit);
// How bright it is on the chest of somebody there, 0 to 100, as whoever looks for them counts it.
float brightness(const Glow &glow, const float feet[3]);
// The light on a thing at `at`, or in the hands of somebody whose feet are there, as one tint for the drawing list.
void light(const Glow &glow, const float at[3], float tint[3], float up = 0.0f);
