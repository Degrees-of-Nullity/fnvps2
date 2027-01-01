// Sound effects: the EE decides what is heard (core/hear.h) and sends one order a frame to the driver on the
// I/O processor, with what speech.cpp has to say. All of it does nothing until sound_start has succeeded.
#pragma once
#include "around.h"
#include "voices.h"
#include <tamtypes.h>

// Loads the driver, and from SOUNDS.DAT what is heard everywhere. Without the file, or when it or the driver is no good,
// the game is silent, and this is false.
bool sound_start();
// The sounds of a room, after sound_silence and region_reset; what must stay in memory is taken from the region.
void sound_room(u32 number);
// Once a frame, after combat_step.
void sound_update(const Combat &c, const Listener &l);
// The same without a fight.
// `there`: whether something of the story that is heard by itself is there.
void sound_play(const Happening *list, int count, const Listener &l, const There &there);
// How loud all but speech is: 1 as it was made.
void sound_loud(float effects);
// Where the player is: which music belongs there. Once a frame, before sound_play.
void sound_here(const Hears &);
// Ends all sounds but speech, music, which fades, and what is heard everywhere. Before another room is loaded; combat_start must follow.
void sound_silence();

// Raw stereo stream access while the opening film owns STREAM(0) (left) and STREAM(1) (right).
bool sound_ready();
void sound_film_begin();
bool sound_film_poll(VoicesAnswer &out);
bool sound_film_can_send();
bool sound_film_send(const VoicesOrder &order);
void sound_film_end(bool send_stop = true);
