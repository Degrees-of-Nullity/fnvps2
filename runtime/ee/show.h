#pragma once
#include "glow.h"
#include "renderer.h"

// Turns the state of the fight into what is drawn: figures, gun, smoke, shots and the display.
// `prompt`: a line in capitals below the middle, or null.
void show(Scene &scene, const Combat &combat, const Glow &glow, bool bars, const FrameStats &last, const char *prompt);
