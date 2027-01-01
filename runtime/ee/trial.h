#pragma once
#include "glow.h"
#include "renderer.h"
#include "text.h"

// People, things and a page of text to look at and to measure: only on a disc made by `roomtool trial`, whose TRIAL.DAT
// says who stands where. On any other disc nothing of this happens.

// Reads the file into the region and adds what is in it to the set. A message when it is damaged.
const char *trial_load(RoomSet &set);
u32 trial_people();
// Adds the first `people` of them, and the page if asked for.
void trial_show(Scene &scene, const Glow &glow, const Letters &small, u32 people, bool page, float dt);
