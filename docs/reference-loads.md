# What shipped PS2 games draw in a frame

Measured on 2026-12-23 in PCSX2 2.8.2 from one-frame GS dumps with `tools/gsdump_stats.py`, driven by
`tools/pcsx2ctl.py`. Only counts are kept; no dump, picture or data of these games belongs in this repository.

| Scene | Triangles sent | Triangle fill | Sprite fill | GS upload |
|---|---|---|---|---|
| San Andreas, alley at the start | 14,100 | 8.4 | 7.4 | 1.4 MiB |
| San Andreas, street, 10 views | 9,500 - 27,900 | 5.3 - 7.8 | 7.4 - 9.4 | 1.1 - 1.9 MiB |
| San Andreas, riot with fire and smoke, 2 views | 15,000 - 18,700 | 9.6 - 20.8 | 9.4 | 1.4 - 1.5 MiB |
| God of War II, first fights indoors, 7 moments | 78,300 - 88,500 | 10.5 - 14.9 | 15.0 | 0.7 MiB |
| Gun, forest by a river, first mission, 5 views | 7,000 - 30,900 | 15.3 - 19.8 | 11.4 - 18.3 | 1.0 - 1.9 MiB |
| Shadow of the Colossus, temple at the start, 2 views | 19,600 and 50,300 | 9.0 - 9.4 | 26.6 | 1.3 - 1.7 MiB |

Fill is in screens of 640x448, inside the scissor and before the depth and alpha tests. Sprite fill
includes clears and full-screen effects.

Check: leaving out slivers that touch no pixel centre, as PCSX2 does, the tool gives 9,595 primitives where
PCSX2 showed 9,543 to 9,575 (San Andreas), and 60,400 where it showed 62,478 a moment later (God of War II).

Limits:
- These are amounts of work, not speed. PCSX2 does not reproduce console timing, so how many frames a
  second a console reaches in these scenes is not known from this.
- San Andreas showed a new frame on every second field, God of War II on every field.
- Few scenes, all early in each game; no interiors in San Andreas.
- Gun and Shadow of the Colossus: a first look, standing at one place each. No fight, no ride and no colossus yet.

## San Andreas outdoors, by distance
Measured on 2026-12-23 with `tools/gsdump_depth.py`, to decide what our outdoors should give up. This is a survey for a
design decision, not an experiment: one game, places chosen by hand, no hypothesis written down first.

How: the player's position was held in memory at each place, the camera turned, and a dump taken for each of 5 or 6
views. For the rides the position was moved along a straight line. One unit is taken as one metre (A).

| Place | Pictures | Triangles sent | GS upload, MiB | Beyond 400 m |
|---|---|---|---|---|
| Open desert | 5 views | 8,600 - 13,000 | 0.7 - 0.8 | 39% |
| Dam and canyon | 5 views | 9,900 - 23,200 | 0 - 0.9 | 29% |
| Village under a cliff | 5 views | 17,300 - 25,900 | 1.1 - 1.5 | 14% |
| Inn by a desert road | 5 views | 17,600 - 24,200 | 0.9 - 1.3 | 12% |
| Desert town (Fort Carson) | 6 views | 25,200 - 35,500 | 1.9 - 2.3 | 8% |
| Street with casinos | 5 views | 13,100 - 29,000 | 1.3 - 1.7 | 4% |
| Desert into the town at 40 m/s | 8 moments | 28,400 - 64,400 | 0.9 - 2.4 | 8% |
| Through the town at 6 m/s | 16 moments | 21,600 - 42,500 | 1.3 - 2.7 | 16% |

- **Fog is a straight line**: from about 57 m to 800 m at every place, but to 550 m in the street with casinos. Nothing
  is drawn beyond its end. In the later pictures of the slow ride the end lay further away, about 1,000 m, so it changes
  with the hour or the place.
- **Far things are cheap, not absent.** Between 400 and 800 m half of the triangles cover 2 pixels or fewer.
- **Textures are small.** The commonest size in a view is mostly 64 x 64, 128 x 128 or 64 x 256, and up to 2.7 MiB are
  sent to the GS for a picture: they are exchanged during the frame, not kept there.
- **Many near triangles carry no distance** (Q = 1): 2 to 29% while standing, 62% in the fast ride. They wear textures of
  64 x 256 and have almost no fog, so they are near. Probably plants (A). They have a row of their own in the tool.

**What this game gave up:** sharp textures, clear air from 57 m on, everything beyond 800 m, and the shape of distant
things. It did not save on triangles near by. What it gave up in pictures a second cannot be seen here.

Limits:
- The player hung in the air with police around, always about nine in the morning, in one kind of weather.
- One place in a forest gave 39,300 triangles in its only recording; no picture shows what was in view, so it is left out.
- "While moving" is a moved position, not a car: no steering, no traffic at speed.
- The first version of the tool divided by empty frames as well and reported half of the triangles. Found by comparing with
  `gsdump_stats.py`; the totals now agree.
