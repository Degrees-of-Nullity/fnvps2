# Requirements

Each row is one wish for the project, in one sentence. Numbers that are missing belong to wishes that say nothing about the game or its code.

- **Laws**: those without which the wish is not fulfilled, not all that touch its subject. `none` when no law holds it.
- **Evidence**: files, lists and tests in backquotes, then in words what no program can say: `By eye:` what is laid beside what, `Owner:` what only the owner can tell,
  `Nothing yet:` what is missing. A wish without a law must have one of them, or a test.
- **Accepted** stays `no` until the owner has seen or played it and says so.

`tools/trace.py` checks every number, name and path here. Films and discs are joined only in a page made on a PC that has them.

## Playable features
| ID | Requirement | Since | Status | Accepted | Laws | Evidence |
|---|---|---|---|---|---|---|
| REQ-01 | Play the full opening from waking up through the end of the battle for the town. | before 2026-12-24 | on disc | no | 9.23, 9.24, 9.40, 9.41, 24.11 | `tools/opening.errands`, `tools/town.errands`, `tools/playthrough.py`, `docs/opening.md` |
| REQ-02 | Play both sides of the town battle to their endings. | 2026-12-24 | on disc | no | 10.24, 24.11 | `tools/town.errands`, `tools/raid.errands`, `tools/playthrough.py` |
| REQ-03 | Switch between first-person and third-person views. | before 2026-12-24 | on disc | no | 5.2, 5.3, 11.10, 23.9 | `docs/guide.md`. By eye: a film that changes from one view to the other |
| REQ-04 | Create a character in the same step order as the original game. | before 2026-12-24 | on disc; some traits remain partial | no | 9.2, 9.12, 9.15, 9.34, 21.6, 21.11 | `tools/opening.errands`, `tools/revision.errands`, `docs/town.md`. By eye: the pages one after another beside those of the original; no law holds their order |
| REQ-05 | Save and load games on memory cards. | before 2026-12-24 | on disc | no | 12.2, 12.3, 12.4, 12.5, 12.8, 12.9, 12.10, 12.21 | `tools/saves.py`, `docs/saving.md` |
| REQ-06 | Provide full aimed fire (VATS) with a target table and slow-motion finishing cameras. | 2026-12-26 | on disc | no | 23.2, 23.3, 23.6, 23.7, 23.8, 23.22, 23.24 | `tools/aimed.errands`, `proofs/tla/Aim.tla`. By eye: a film of the last shot |
| REQ-07 | Support all opening weapon types and limb damage in every fight without trimming. | 2026-12-26 | on disc | no | 11.1, 11.28, 11.44, 21.23, 21.24, 21.26 | `tools/blast.errands`, `tools/raid.errands` |
| REQ-08 | Include severed and exploded limbs in release 0.1.0. | 2026-12-26 | on disc | no | 21.30, 21.31, 21.32, 21.34, 21.36 | `tools/raid.errands`. By eye: a film of a fight, for caps and the flying part |
| REQ-09 | Drop dead bodies onto terrain physics without grabbing or dragging. | 2026-12-25 | on disc | no | 19.27, 19.28, 19.29, 19.30 | `docs/release.md`. By eye: a film of somebody who falls on a slope and on stairs |
| REQ-10 | Hold L1 for GTA-style target lock that locks only onto enemies. | 2026-12-26 | on disc | no | 24.6 | `proofs/tla/LockOn.tla`, `docs/guide.md` |
| REQ-11 | Show in-fight control hints when the player needs them. | 2026-12-26 | on disc | no | 24.9 | `tools/lesson.errands`, `docs/guide.md` |
| REQ-12 | Offer five difficulty levels with normal as the default. | 2026-12-26 | on disc; multipliers follow NVForever estimates | no | 24.7, 24.8 | `tools/raid.errands`, `docs/release.md` |
| REQ-13 | Slow down overburdened carriers and injure actors on high falls. | 2026-12-25 | on disc | no | 21.21, 21.22 | `docs/release.md` |
| REQ-14 | Wear down player gear and let dropped items lie on the ground. | 2026-12-25 | on disc; other actors' gear does not wear | no | 26.1, 26.2, 26.3, 27.1, 27.2, 27.6 | `proofs/tla/Drop.tla`, `docs/belongings.md` |
| REQ-15 | Prevent quest items from being dropped, stored, or sold. | 2026-12-25 | on disc | no | 21.20 | `docs/belongings.md` |
| REQ-16 | Play the opening film with a two-press skip. | 2026-12-26 | on disc | no | 24.12, 24.13 | `proofs/tla/Film.tla`, `format/film.md`. By eye: the film on the disc beside the original's |
| REQ-17 | Show a loading screen at door transitions like the original game. | 2026-12-26 | on disc | no | 25.2, 25.4, 25.5 | `docs/reference-loads.md`. By eye: the page beside the original's |
| REQ-18 | Indicate whether the player is hidden or detected. | 2026-12-27 | on disc | no | 24.10 | `tools/sneak.errands`, `docs/guide.md` |
| REQ-19 | Cover as many core gameplay features as possible, including wait/sleep, theft, perks, map, hacking, radio, and day/night. | 2026-12-27 | on disc but for theft and the radio | no | 20.1, 20.5, 20.6, 20.7, 20.8, 20.9, 21.1, 21.7, 21.8, 28.1, 28.2, 28.3, 28.4, 28.5, 28.6, 28.7, 28.8, 34.1, 34.2, 34.3, 34.5 | `tools/locks.errands`, `docs/roadmap.md`. Nothing yet: theft, radio |
| REQ-20 | Expand gradually to the whole base game and later its add-ons. | 2026-12-24 | after 0.1.0 | no | none | `docs/whole-game.md`, `docs/roadmap.md`. Nothing yet: it begins after 0.1.0 |
| REQ-21 | Target a dual-layer DVD layout by default for the whole game, while keeping 0.1.0 on one layer. | 2026-12-25 | after 0.1.0; 0.1.0 fits on one layer | no | none | `docs/whole-game.md`. Nothing yet: two-layer disc default begins after 0.1.0 |
| REQ-22 | Keep each saved game within 1 MiB and retain two saves per 8 MiB memory card (2 MiB at most). | 2026-12-25 | current saves are a few KiB; limit test scheduled | no | none | `format/save.md`. Nothing yet: 1 MiB cap law and 50 KB/s write-time budget in `docs/saving.md` are for 0.2.0 |
| REQ-122 | Implement the rules and opponent of the card game Caravan without console, drawing, or game files. | 2027-01-02 | rules and opponent tested | no | 60.1, 60.2, 60.3, 60.4, 60.5, 60.6, 60.7, 60.8, 60.9, 60.10, 60.11, 60.12, 60.13 | `docs/caravan.md`, `proofs/tla/Caravan.tla`, `proofs/esbmc/caravan.cpp`, `proofs/esbmc/caravan_bet.cpp`, `runtime/play/caravan.cpp`, `converter/crates/playcheck/tests/caravan.rs`. Nothing yet: menu page, card pictures, and game decks belong to later issues |

## Smoothness and presentation
| ID | Requirement | Since | Status | Accepted | Laws | Evidence |
|---|---|---|---|---|---|---|
| REQ-30 | Hold a steady 30 frames per second in most play including combat. | before 2026-12-24 | zero late frames in PCSX2 fights; real console untested | no | 10.17, 17.3, 17.4 | `tools/playthrough.py`, `tools/bench.py`, `docs/cost-model.md`. Nothing yet: a real console |
| REQ-31 | Keep play feeling smooth through memory and processor optimization. | 2026-12-27 | measuring | no | 10.3, 14.13, 17.3 | `tools/cost.py`, `docs/cost-model.md`. Owner: how it feels to play |
| REQ-32 | Keep enemies and combat actors at least as capable as peers in comparable PS2 open-world games. | 2026-12-27 | reworking | no | 11.33, 11.34, 11.36, 11.37, 11.42 | `docs/fighters.md`, `proofs/tla/Bodies.tla`. By eye: a film of a fight beside one of the other game; the laws hold only that nobody acts foolishly |
| REQ-33 | Render the status device and important props sharply. | 2026-12-27 | reworking | no | none | `format/actor.md`. By eye: the same place and thing beside the original's picture; no law says that something is sharp |
| REQ-34 | Provide a clear interface following direction A. | 2026-12-24 | on disc | no | 9.1, 9.6, 9.16, 9.17, 9.18, 9.48, 30.1, 30.2, 30.3, 30.4 | `docs/interface.md`. By eye: every page beside the drawing of direction A |
| REQ-35 | Keep ground transitions and walking free of visible pops or jarring cuts. | 2026-12-25 | adjusted; pending final check | no | 10.14, 10.18 | `tools/walk.errands`, `docs/outdoors.md`. By eye: the film of the walk through the town |
| REQ-36 | Keep nearby trees and outdoor props from popping into view while walking or running. | 2026-12-27 | converted land needed; pending final check | no | 10.14 | `docs/outdoors.md`. Test: `what_changes_at_a_border_looks_small_from_there`. By eye: a run through the town, beside GTA San Andreas |

## Build and release
| ID | Requirement | Since | Status | Accepted | Laws | Evidence |
|---|---|---|---|---|---|---|
| REQ-40 | Convert only from the player's own game copy and redistribute no original game assets. | before 2026-12-24 | present | no | none | `test_leaks_are_refused`, `test_the_engine_as_large_as_it_is_fits_and_one_with_a_room_does_not`, `tools/package.py` |
| REQ-41 | Run from a DVD image on all PlayStation 2 console revisions. | before 2026-12-24 | tested in PCSX2 only | no | none | `the_outer_disc_has_a_size_that_everything_takes`, `inner_and_outer_discs_are_told_apart`, `docs/release.md`. Nothing yet: no console of any kind has run it |
| REQ-42 | Produce identical disc output from the same game folder. | 2026-12-24 | on disc | no | 19.13, 24.14 | `reproducible`, `the_key_follows_all_that_matters`. By hand on 31 December and 1 January: two PCs, an empty cache and a full one, and the program of the release zip, each time the same disc, byte for byte |
| REQ-43 | Convert directly from a standard Steam game folder. | 2026-12-27 | on disc | no | none | `steam_libraries_are_read_in_both_forms`, `every_shop_is_looked_at_and_each_game_named_once`, `converter/crates/fnvps2/src/find.rs`. By eye: the window finds the Steam folder by itself. Nothing yet: a whole conversion from that folder; the discs so far were made from a copy of it |
| REQ-44 | Name the project FNVPS2, label it unofficial, and version releases as 0.x. | 2026-12-24 | present | no | none | `converter/crates/fnvps2/src/style.rs`, `tools/package.py`. By eye: the first line of the program, the start screen, the page of the download |
| REQ-45 | Release version 0.1.0 on 1 January 2027 with a trailer. | 2026-12-24 | ready, not yet public | no | none | `docs/release.md`. Owner: publishes both |
| REQ-46 | Ensure recorded footage matches actual gameplay except for intentional artistic framing. | 2026-12-27 | done for the trailer of 0.1.0 | no | none | By eye: the film beside the same minute played |

## Engineering workflow
| ID | Requirement | Since | Status | Accepted | Laws | Evidence |
|---|---|---|---|---|---|---|
| REQ-50 | Use formal methods to specify before coding and tests to control quality after coding. | 2026-12-24 | partial | no | none | `docs/quality.md`, `docs/proofs.md`, `proofs/tla/run.py`, `proofs/esbmc/run.py` |
| REQ-51 | Use TLA+ as the sole state-machine modelling language and track MC/DC for chosen functions. | 2026-12-24 | present | no | none | `proofs/tla/run.py`, `tools/reached.txt`, `test_the_tests_never_show_less_than_before`, `docs/quality.md` |
| REQ-52 | Keep tests genuinely useful and remove duplicate checks. | 2026-12-24 | partial; duplicate pruning pending | no | none | `tools/breaks.py`, `tools/mutants.py`, `test_a_break_that_no_test_notices`, `docs/test-design.md`. Nothing yet: tests that ask the same twice are not sought |
| REQ-53 | Keep external modules separate with one-command updates pinned to releases. | 2026-12-24 | present | no | none | `tools/sync_nvforever.py`, `docs/modules.md` |
| REQ-54 | Maintain bidirectional traceability from requirements to every project artifact. | 2026-12-25 | present: a step of the checks and a page | no | none | `tools/trace.py`, `tools/test_trace.py` |
| REQ-55 | Damage nothing on the PC where it is built and checked, and leave it usable meanwhile. | before 2026-12-24 | maintained | no | none | `test_steps_beside_each_other_keep_to_the_threads_and_to_their_order`, `nothing_is_written_in_a_game_folder`, `docs/development.md`. Owner: notices when the machine is slow |
| REQ-58 | Up takes the one thing that the player chose in the bag, never another; the bag says how the first time it is open. | 2026-12-30 | present | no | 24.17, 24.18, 24.20 | `runtime/play/quick.cpp`, `up_takes_what_was_chosen_and_nothing_else`, `the_bag_says_once_what_the_key_is_for`, `each_kind_in_the_bag_is_told_once_on_its_own` |
| REQ-59 | Left and right go through up to five weapons that the player chose, not through all that are carried. | 2026-12-30 | present | no | 24.16, 24.18 | `proofs/tla/Quick.tla`, `the_places_go_as_in_the_model`, `left_and_right_bring_what_was_chosen` |
| REQ-63 | What is taken from anyone, living or dead, is no longer seen on them: without a hat or glasses the bare head, without clothes the underwear, in their own face and skin. Children and creatures stay as they are. | 2026-12-31 | present | no | 58.1, 58.2, 58.4, 58.5 | `runtime/play/under.cpp`, `format/under.md`, `what_is_taken_is_not_seen_any_more`, `nobody_undresses_a_child_or_a_creature`. By eye: a person stripped of hat, glasses and clothes on the disc, in their own face and skin |
| REQ-66 | Make the disc without a command line: a window in which one chooses the game, the place of the disc and how hard the PC may work, with what it costs said before; it can be stopped and goes on later. | 2026-12-31 | present | no | 59.1, 59.2, 59.3, 59.4 | `converter/crates/fnvps2/src/window_shown.rs`, `it_understands_what_the_program_says`, `the_command_is_one_that_the_program_takes`, `every_pace_choice_makes_a_valid_opening_command`, `warnings_hold_at_the_exact_memory_and_busy_borders`, `progress_never_goes_back_across_steps_or_malformed_lines`, `stopping_with_one_pace_and_resuming_with_another_reuses_the_same_cache`. By eye: the Win32 window controls, cost text and Stop button on Windows |
| REQ-67 | A blast is seen as one: fire, smoke and dust, and whom it kills is thrown. | 2026-12-31 | on disc | no | 11.48, 19.36 | `runtime/play/fireball.cpp`, `a_blast_flashes_burns_smokes_and_is_gone` |
| REQ-95 | Whoever looks straight up sees a whole sky, not a circle put together from pieces. | 2027-01-01 | present | no | 10.50 | `the_sky_is_whole_right_up_to_the_top`; By eye: the sky drawn on the PC beside what it should be; and straight up in PCSX2, on the disc before and the one after |
