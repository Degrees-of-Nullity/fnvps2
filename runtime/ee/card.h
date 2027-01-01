// The memory cards: does what the keeper of the saves asks for (keeper.h), one thing at a time and without waiting for it.
#pragma once
#include "keeper.h"

void card_start(uint32_t story); // finds the driver; `story`: names the folder, so that every story has its own
void card_turn(play::Keeper &);  // takes what has come, begins the next thing. Once a picture is enough
