// Opening film playback on the console (format/film.md, laws 24.12 to 24.15).
// Uses direct PS2 hardware IPU (IDEC) for kind = 1 MPEG-2 I-frames over FILM v3.
#pragma once
#include "style.h"

// True when LOADS.DAT contains a valid FILM v3 header (offsets 56..72).
bool film_available();

// Plays the opening film from LOADS.DAT with stereo SPU2 ADPCM, two-press skip (law 24.13), and its words
// when `subtitles` is on (laws 40.4, 40.5; on from the start).
// Caller must have called region_release() beforehand and must call region_start() + load() afterwards
// so temporary decode buffers never reduce the gameplay region (law 24.15).
void film_play(const StyleHeader &style, bool subtitles);
