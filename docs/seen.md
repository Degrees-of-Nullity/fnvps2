# What the eye sees: the opening, both sides of its fight

> A diary of December 2026, kept as it was written. Much of it was mended since: [release.md](release.md) says how version 0.1.0 is.

Looked at on 25 December in PCSX2 with the disc of `build/try17`, played by the player of code. **Stopped early, on request**: see "Not looked at" at the end.
Pictures are named `run/number` and lie in `build/eye/`, which is not in git. People are named by their numbers. Yaw is in radians, as the player's.

| Run | Pictures | Looked at |
|---|---|---|
| town, from the eyes | 524, to the end of the list | every one |
| raid, from behind | 459, to the end | every one |
| raid, from the eyes | 454, to the end | 1 to 49 not; 50 to 454 every second or third |
| town, from behind | 32, broken off in the doctor's house | none |
| lesson, both ways | not run | its errands are, line for line, the beginning of town and raid |

Causes are read from the code, not tried: nothing was changed. "Guess" means that not even the code was followed to the end.
C is the converter, E the engine.

## Wrong, worst first

| # | Where | What is wrong | How often | Picture | Cause | |
|---|---|---|---|---|---|---|
| 1 | every place outdoors; worst the settler at the third well (000e19cd, -63411,-16832) and the teacher 00104E85 | bodies of too few triangles: legs are cones, skirt and sleeves torn, a strip of skin stands off the teacher's collar, one arm has holes | every talk and fight outdoors | town-eyes/0119, 0120, 0228-0234; raid-eyes/0078, 0132 | `converter/crates/fnvps2/src/opening.rs:286`: outdoors everybody gets the least, 600 | C |
| 2 | talks with the leader 00104C68 (000e1aa6, -66463,-2627) and the doctor 00104C0F | the writers' notes to the actors, in curly brackets, stand in the spoken text | 3 lines seen, surely more | raid-behind/0295, 0338; town-eyes/0341 | `converter/crates/gamedata/src/story/make.rs:501`: the text is taken as it is; no place found that takes the notes out | C |
| 3 | saloon 00106185, talk with the keeper 00104C6D, player at -283,-134,3456, yaw -2.54 | the teacher stands between: the back of her head fills the picture for the whole talk. From -372,-146 both stare at the player, shoulder to shoulder | in all 3 runs, one of them hidden | raid-behind/0277-0282; raid-eyes/0294-0300; town-eyes/0274-0279 | `runtime/play/play.cpp:253` turns the eyes to who speaks, nobody makes room | E |
| 4 | everywhere someone dies | the dead lie as stiff as boards on their backs, legs together, feet in the air; while falling they tip over like a plank | every death of a person | town-eyes/0440, 0449, 0506; raid-behind/0447-0454 | `runtime/play/people.cpp:733` `lay` turns the standing pose around the feet | E |
| 5 | second well (000e1abe, about -65790,-14858) | dead geckos lie half in the ground, tail up | most of them | town-eyes/0108; raid-behind/0116, 0129 | the same `lay`: lifted by 0.16 of the height only (guess) | E |
| 6 | all fights from the eyes | the weapon hangs in the air without hands; when aiming it hides the target, and the flash of the shot covers it whole | always | town-eyes/0069; raid-eyes/0132, 0439, 0451 | `runtime/ee/show.cpp:123-126`; no hands is decided in `docs/opening.md`, the size of the flash is not | E |
| 7 | leader 00104C68 | face broken: a patch of hair over one half, red mouth, chin and forehead | always, but he is mostly small in the picture | town-eyes/0510; offline with `fnvactor` | hair painted on the skin, `converter/crates/actor/src/make.rs:375`, `face.rs:64` (guess) | C |
| 8 | 00104C6D, 00104E85, old man 00104C80 on the porch (-67773,3556) | hair is flat paint on the skull, so both women look shaven; red nose, dark red face with a yellow nose | always | raid-eyes/0294; town-eyes/0274; raid-behind/0058 | the same | C |
| 9 | water tower on the hill, from the street (-70647,3684) up to about -64000,9500 | a piece of its roof hovers above the tank; nearer it is a block without legs; the legs come only just before one is there | every walk that way | raid-eyes/0177, 0181, 0183, 0187; town-eyes/0156-0162 | far models, `converter/crates/outdoors/src/pieces.rs:530`, what is thin is left out (guess) | C |
| 10 | all ground outdoors | sand, gravel and road meet in hard straight edges, triangles and steps | everywhere | raid-eyes/0098, 0118, 0183, 0187; town-eyes/0092, 0134 | one texture for each square, `converter/crates/outdoors/src/trial.rs:574` `blend`; known in `docs/outdoors.md` | C |
| 11 | talks with many answers | the panel covers half of the picture and the speaker's mouth or whole face | most talks with 4 answers | town-eyes/0305-0343; raid-behind/0350, 0295 | the eyes aim at the face, not above the panel, `runtime/play/play.cpp:253-261` | E |
| 12 | second well, looking at the mountain (-65722,-14461, yaw -1.78) | an orange patch like flames in the sky, with a hard lower edge | each visit | raid-behind/0114; raid-eyes/0118; town-eyes/0105 | a layer of cloud in `converter/crates/outdoors/src/sky.rs:50` (guess) | C |
| 13 | rocks beside the path (000e1ab6, -67095,-9281) and others | shaded sides are nearly black and, close up, fill the picture without any detail | each walk to the wells | raid-eyes/0104, 0110, 0267; town-eyes/0093, 0215 | light baked into the corners (guess) | C |
| 14 | third well's road (000e19c5, -63447,-13576 to -63283,-15182, yaw -1.0 to -1.54) | the land ends in a line as straight as a knife, with bright slits | each visit | town-eyes/0115-0118; raid-behind/0124-0126; raid-eyes/0128 | the farthest ring of ground (guess) | C |
| 15 | view down from the hill (000dadb7, -62738,11352, yaw -2.14) and other far views | houses and signs in the distance are dark boxes; white dots between them | far views | raid-eyes/0197; town-eyes/0117, 0160 | cards and far models, `pieces.rs:584` (guess) | C |
| 16 | street fight | bat and knife lie beside open palms; some attackers show no weapon at all | several in each fight | town-eyes/0392, 0393, 0399, 0497 | the hand has no closed pose; `runtime/play/people.cpp:848` hangs the weapon on its bone (guess) | E |
| 17 | from behind, beside a rock, a bush or a person | what stands between camera and player fills the picture | now and then | raid-behind/0171, 0304, 0119, 0213 | the camera moves for walls only (guess) | E |
| 18 | doctor's talk, player at 1878,1140,7360, yaw 0.05 | he sits side-on, small and dark, and never turns his head | whole talk | town-eyes/0332-0343 | who sits is not turned (guess) | E |
| 19 | leader 00104C68 at his wall | begins the talk with his face to the wall | seen once | raid-behind/0294 | not looked for | E |
| 20 | tasks shown at the upper left | long ones are cut in the middle of a word with dots | 2 tasks | town-eyes/0048, 0317, 0357 | not looked for | E |
| 21 | messages at the upper left | "Done" comes long after "Next", up to minutes late; "1 experience points" | often | raid-behind/0339-0341, 0392; raid-eyes/0106-0110 | they wait in one line (guess) | E |
| 22 | a person who is already speaking | the label to talk still stands below her, over the spoken text | outdoor scenes | raid-eyes/0246; raid-behind/0095-0099 | not looked for | E |
| 23 | porch of the saloon, dead trees, power lines | bulbs hang without a wire; branches and lines are dotted | always | raid-behind/0058; raid-eyes/0177 | too thin for the picture (guess) | C |
| 24 | bushes along the paths | flat brown cards | everywhere | raid-eyes/0098, 0267; town-eyes/0088 | cards, `pieces.rs:584` | C |

Not seen in what was looked at: holes in the ground, sky through walls, people walking on the spot, machine names.
That says nothing about what flickers or jumps between two pictures: they are 3 to 5 seconds apart.

## Looks best, for the trailer

| # | What | Place and position | Yaw | Picture |
|---|---|---|---|---|
| 1 | waking up at the doctor's, light falling in | 00103df9, 2257,2318,7360 | -1.57 | town-eyes/0003-0020 |
| 2 | first look over the valley from the doctor's door | 000daebb, -73004,1369,8689 | 0.34 to 0.59 | town-eyes/0046-0048 |
| 3 | saloon front with neon and bulbs, attackers before it | 000daeb9, -69110,2668 | 0.64 | town-eyes/0508-0515 |
| 4 | the same street from the other side, fight from behind | 000daeb9, -66956,2492,8349 | 2.42 | raid-behind/0454 |
| 5 | saloon indoors, sun through the windows | 00106185, 108,-642,3456 | 0.88 | town-eyes/0304-0315 |
| 6 | filling station indoors, the lamp on the counter | 00109038, 596,-5704,7552 | 0.52 | raid-behind/0314 |
| 7 | store indoors, green light, the storekeeper whole in the picture | 001057f1, -559,728,544 | -1.76 | raid-eyes/0383 |
| 8 | first well: two geckos, windmill, tank | 000e1ab6, -67768,-11691,7612 | -1.53 | raid-eyes/0108 |
| 9 | the doctor's house on its hill, windows lit | 000daebb, -71681,1934,8368 | -2.67 | raid-eyes/0397 |
| 10 | water tower and graves against the sky, close | 000dadb7, -62784,10964,10103 | 0.91 | raid-eyes/0187 |

Shots 4 and 5 of the plan for the trailer fit number 2; shot 6 number 8, but not the dead there (5 above); shot 8 numbers 3 and 4.
Keep faces small outdoors, and do not show the leader or the settler close up.

## Not looked at

- The town's fight from behind, and the lesson as a list of its own.
- Nothing was visited a second time from other sides: no close-up of 00104C68 on the disc, the patch in the sky, the tower or the dead.
- Whether the defenders fight in the town's fight: none was seen near the player, but the scene was not gone through again.
- The pages of the journal and of making the character were seen only as the lists pass through them.
- Flicker, jumping pictures, movement and sound: single pictures do not show them.
