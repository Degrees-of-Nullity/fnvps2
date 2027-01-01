#pragma once
#include "player.h"

constexpr float DOOR_REACH = 150.0f;

// The door in front of the player that is within reach, or null.
const RoomDoor *door_ahead(const RoomHeader *room, const Player &p);
// Puts the player where `door` leads; `room` is the room behind it.
void door_enter(Player &p, const RoomHeader *room, const RoomDoor &door);
