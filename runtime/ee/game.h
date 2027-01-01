// A disc with a story: joins runtime/play with the disc, the controller, the sound and the drawing.
#pragma once
#include "style.h"
#include <tamtypes.h>

// `story` is STORY.DAT and stays where it is. Before region_start. Does not come back; a message when it cannot go on.
const char *game_run(const void *story, u32 size, const StyleHeader &style);
