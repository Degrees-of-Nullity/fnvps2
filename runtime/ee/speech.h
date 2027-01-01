// Spoken lines, read from the disc while they are heard. One at a time. What it knows is at most one frame old.
#pragma once
#include "hear.h"
#include <tamtypes.h>

// Speaks a clip of SPEECH.DAT; a line that is spoken is replaced. `at`: where in the room; null: everywhere the same.
// `level`: 1 as recorded. False: it cannot be heard, as there is no such clip or no sound at all.
bool speech_play(u32 clip, const float *at, float level);
// The same, for a line that the story asked for: what is still to be heard of it is told (docs/invariants.md, 39.1, 39.3).
bool speech_ask(u32 clip, const float *at, float level);
// Seconds of the line asked for last that are still to be heard: nothing while no voice runs or `speech_play` asked for it; a great number
// while the disc has not brought its length yet. Read once a picture, right before the game's step.
float speech_left();
void speech_stop();
// Seconds of the last line that were heard: 0 until the voice begins, its whole length after its end.
// Nothing is spoken: the line has ended, was stopped, or could not be read.
bool speech_done();
// How far the mouth is open, 0 to 1.
float speech_mouth();

// What people do while they talk, as it lies behind the last clip (acts.h, unchecked): free() it. Null: there is nothing.
void *speech_acts(u32 *size);

// For sound.cpp alone.
void speech_start(); // once the driver runs
void speech_answer(const VoicesAnswer &a, u32 when); // when: in cycles
void speech_order(VoicesOrder &order, const Listener &l);
void speech_sent();
void speech_after_film();
