# What the engine must keep to

Each law has a claim, a status, a proof or a test, and what it depends on. The row of the Summary alone links it: ``Test: `name` ``, and
`Not asked:` for what the claim says beyond its tests. A test that the text further down mentions is no link.

| Status | Meaning |
|---|---|
| PROVED | in machine arithmetic: the argument uses only integers, control flow or comparisons |
| PROVED (reals) | the argument is exact for real numbers; what rounding does to it is stated beside it |
| TESTED | no proof; a test looks for counterexamples |
| ASSUMED | nothing checks it here |

A law is never better than what it depends on. Tests are in `converter/crates/corecheck/tests/laws.rs` or, for 1.5 to 1.8, 2.3 and 2.4 (`playcheck/tests/cast.rs`), in
`people.rs` and `menus.rs` beside it, unless another file is named: `cargo test --release -p corecheck --test laws -- --nocapture`. They run the engine's own code.

## Numbers
The EE's FPU and the VU round towards zero, have no denormals, no infinity and no NaN; a result that is too large
becomes the largest number. The PC rounds to nearest. `u` = 2^-23 bounds the relative error of one operation here, twice
the PC's. Tests marked **(Z)** run twice, the second time with the PC's FPU set to round towards zero and to drop
denormals. That is not the whole console: its products can also be wrong in the last bit, and its overflow differs.
Where a proof counts roundings, doubling `u` covers the last bit. `R` is the greatest distance of the eye and of
any vertex from the origin.

ASSUMED throughout: the compiler; VIF1, VU1, GIF, GS and DMA behave as ps2tek and PCSX2's source describe them; ps2sdk's `draw_texture_transfer`
stays within its 1,024 bytes. No console has run any of this.

## Summary
| | Law | Status |
|---|---|---|
| 1.1 | A triangle of a batch that is sent is drawn by VU1, or its visible part by the cutter | PROVED (reals); rounding covered for R <= 18,000; TESTED to 32,000. Test: `tools/test_world_vsm.py`, `coverage_of_rooms`, `coverage_of_large_rooms`, `coverage_far_from_the_origin`, `safe_points_are_drawn_by_vu1`, `the_gun_in_the_hands_is_drawn_whole` |
| 1.2 | The same for parts, with axes of any length | PROVED (reals); TESTED. Test: `coverage_of_parts` |
| 1.3 | No batch and no part on the screen is left out | PROVED (reals); TESTED. Test: `a_part_on_the_screen_is_not_left_out` |
| 1.4 | The room's visible sets hold everything that is seen | ASSUMED, false in rare cases |
| 1.5 | A triangle of an actor that is on the screen is drawn there, whole or in pieces, never both | PROVED (reals); TESTED. Test: `coverage_of_actors`, `people_who_share_a_file` |
| 1.6 | An actor that is left out was not on the screen, in any pose | PROVED (reals); TESTED. Test: `an_actor_on_the_screen_is_not_left_out` |
| 1.7 | The same as 1.2 and 1.3 for things that came with the room; clear panes of things are drawn after everything solid and room glass, before additive light | the same code; TESTED. Test: `coverage_of_things`, `clear_panes_of_things_come_after_everything_solid` |
| 1.8 | The menus' quads are drawn in the order of their list, each at its place with its own texture; letters texel for dot | TESTED. Test: `quads_are_drawn_in_order`, `letters_are_sharp_and_in_their_places`, `dots_and_pixels` |
| 1.9 | A text broken into lines keeps all its characters and the width | TESTED. Test: `lines_hold_the_text_and_keep_to_the_width` |
| 1.10 | Each point of an actor is as bright as flat + strong x max(0, n . l), and never more than all; a room's table gives the light on its walls | TESTED. Test: `tools/test_world_vsm.py`, `every_point_is_as_bright_as_the_simple_sum_says`, `no_light_and_no_normal_leaves_the_range`, `a_body_is_brighter_where_the_light_comes_from`, `lights_that_cancel_leave_their_light`, `pieces_have_the_light_of_their_points`, `the_engine_finds_the_place` |
| 1.11 | What lies on a surface, as a sign on a wall or a pane in its frame, is seen before it, however much both are reduced | TESTED. Test: `a_pane_stays_before_its_wall`, `a_pane_that_is_a_thing_of_its_own_stays_too`, `a_sign_in_a_hollow_is_seen_after_reducing` |
| 1.12 | What shines by itself does so whatever falls on it; what has its light from elsewhere is as bright as that at the hour of the land, and what only an animation shows is not there | TESTED. Test: `what_shines_does_so_in_the_dark`, `what_has_its_light_from_elsewhere_is_dark_when_that_is`, `what_an_animation_makes_visible_is_not_there`, `people_get_the_light_of_the_room` |
| 1.13 | Colours are cut to 5 bits with a table that loses nothing on average, so weak light stays one colour | TESTED: the test machine refuses every picture whose table is not each number from -4 to 3 twice. Test: `coverage_of_rooms` |
| 1.14 | What hangs on a wall indoors, as a picture or a sign, is drawn 2.5 steps of the depth nearer than it is for each surface under it, up to three, at every distance and where it is cut, and nothing else is; on the screen it stays where it is. What is large, thick, or has something else close before it stays as it is | TESTED; MEASURED: six pieces on the walls of the first house lost 2,213 dots in their worst views, now 351. Not asked: small things on shelves, and somebody who leans on a picture, seen from beyond 900 units. Test: `what_hangs_on_a_wall_is_drawn_before_it`, `what_hangs_on_a_wall_is_marked_and_nothing_else`, `chains_fit` |
| 1.15 | Indoors a surface is cut where the light in the middle of an edge, or of a triangle, is unlike what its corners make of it (by more than 0.06 before the room is brightened), down to edges of 96 units, at most four times, and on both sides of the edge; where the light is even nothing is cut | TESTED. Test: `a_lamp_before_the_middle_of_a_wall_lights_its_middle`, `what_is_cut_is_cut_on_both_sides`, `even_light_cuts_nothing` |
| 1.16 | Nothing flat vanishes from a room because it has a front and a back, and where a stone, a beam or anything else shares an edge with a large piece of the building that edge stays | TESTED. Test: `a_sheet_with_a_front_and_a_back_does_not_vanish`, `a_stone_keeps_the_edge_that_it_has_with_the_floor` |
| 1.17 | The colours of a picture with a palette are those with which it is least wrong as a whole, each difference squared: a small mark in a colour of its own keeps it, however many shades the rest has | TESTED. Test: `a_small_mark_keeps_its_colour` |
| 1.18 | What has holes is no darker at their edges than within: a texel that is not seen has the colour of the visible ones beside it, for the console mixes neighbours, colour and all | TESTED. Test: `what_has_holes_has_no_dark_edge` |
| 1.19 | What is solid in a room is as light on the screen as it was reckoned: the cut to 5 bits takes 4 of 255, and the fog, which is the haze outdoors and has nothing to do in a room, mixes as much white in; what is dark is off by less than 1 on the average | TESTED, as the GS does its sums. Test: `what_is_solid_in_a_room_keeps_its_light` |
| 2.1 | A chain is never longer than what is set aside | PROVED; TESTED, the bound is reached exactly. Test: `chains_fit`, `accepted_actors_write_no_more_than_was_set_aside` |
| 2.2 | Packets, VU memory, counts, coordinates, depths and colours fit | PROVED, mostly `static_assert`. Test: `packets_fit`, `tools/test_world_vsm.py` |
| 2.3 | No list of quads takes more than its share of the chain | PROVED; TESTED. Test: `too_many_quads_are_left_out`, `chains_fit` |
| 2.4 | No texture reaches into another or into a palette | PROVED; TESTED on the PC. Test: `textures_do_not_reach_into_each_other` |
| 3.1 | On the ground, clear of all solids stays clear | PROVED. Test: `walking_keeps_clear_and_goes_through_nothing` |
| 3.2 | On the ground, no solid beside the body is passed through | PROVED (reals); TESTED. Test: `walking_keeps_clear_and_goes_through_nothing` |
| 3.3 | A fall does not pass a floor | PROVED; TESTED. Test: `nobody_falls_through_a_steep_wall` |
| 3.4 | Who has a floor below him always has one | PROVED; TESTED. Test: `nobody_leaves_a_closed_room`, `nobody_falls_through_a_steep_wall` |
| 3.5 | Who has ground below is not put back to the start, however deep a valley is | TESTED. Test: `a_deep_valley_is_not_the_end_of_the_world` |
| 3.6 | A jump is 61.6 high at any rate, ends at a ceiling, and leads out of a hollow of up to 95 units | TESTED. Test: `a_jump_is_as_high_as_in_the_game`, `a_jump_leaves_a_hollow`, `a_head_does_not_go_through_a_ceiling`, `the_player_jumps` |
| 3.7 | Who crouches keeps clear with the lower body, comes under what is too low to stand in, and stands up only where there is room | TESTED. Test: `crouching_keeps_clear_and_nobody_stands_up_into_anything` |
| 3.8 | Whoever is here with a floor below them comes to rest on it, whether they walk or not, alive or dead | TESTED. Test: `who_does_not_walk_falls_too` |
| 3.9 | Who came to rest where nobody can stand goes on from there | TESTED. Test: `who_rests_over_a_gap_walks_on`, `who_jumped_onto_too_low_a_place_walks_on`, `nobody_walks_into_a_step_too_low_to_stand_on`, `a_valley_far_below_the_start_is_not_a_fall_out_of_the_world` |
| 3.10 | Nobody walks through what has a model of its own and is as solid as it looks: at least 30 units wide each way and 40 high, with the walls of the game near all that is seen of it. Bushes, papers and what can be taken stop nobody | TESTED; held against the game: the machine, a refrigerator, a rock and a still of the opening are such, of 80 things. Not asked: people and shots, which have their own rules. Test: `a_thing_stops_who_walks_when_it_is_as_solid_as_it_looks` |
| 4.1 | A link can be walked in at least one direction | PROVED. Test: `ways_are_shortest_and_lead_nearer` |
| 4.2 | Distances are shortest, and the way given leads to a nearer square | PROVED; TESTED. Test: `ways_are_shortest_and_lead_nearer` |
| 4.3 | Who follows the ways arrives | TESTED in the demo only. Test: `who_follows_the_ways_arrives` |
| 4.4 | Every answer of a walking map leads to the goal, and it is there after so many steps | PROVED; TESTED. Test: `a_search_ends_and_every_answer_leads_to_the_goal` |
| 4.5 | A step looks at no more than so many triangles | PROVED for the search; TESTED. Test: `a_search_ends_and_every_answer_leads_to_the_goal` |
| 4.6 | Who goes where the map says arrives, and keeps away from its rim | TESTED. Test: `who_goes_where_he_is_told_arrives`, `everybody_gets_everywhere` |
| 4.7 | No walking map has the number of one before it, so nobody goes on with a triangle of another map, also after loading | TESTED. Test: `no_map_has_the_number_of_an_earlier_one` |
| 5 | The grid walk finds the nearest hit | PROVED (reals); within 0.1 units in practice, TESTED. Test: `rays_miss_nothing` |
| 5.1 | The camera's ball goes through no solid, and holds the near plane | PROVED (reals); TESTED. Test: `a_ball_goes_through_nothing`, `a_ball_goes_through_no_box` |
| 5.2 | Seen from behind, nothing solid is between the player's head and the camera, nor as near to it as the near plane reaches | follows from 5.1; TESTED. Test: `the_camera_behind_goes_through_nothing`, `the_camera_stays_out_under_a_low_roof_after_a_step_down` |
| 5.3 | What is named lies under the cross in this picture and within reach of the player, not of the camera | TESTED. Test: `the_camera_behind_goes_through_nothing` |
| 6 | After a successful check no read or write is out of range | PROVED; TESTED. Test: `accepted_files_are_read_within_their_bounds`, `damaged_rooms_are_refused` |
| 7 | Fight: bounds, and there is always a next wave | PROVED; TESTED. Test: `fights_stay_within_their_bounds_and_go_on` |
| 8.1 | If every read ends within T, a spoken line is heard whole and without a pause | PROVED (reals); TESTED. Test: `a_line_is_heard_whole_when_every_read_ends_in_time`, `the_time_allowed_is_not_far_from_the_time_that_is_needed` |
| 8.2 | However late a read is, the voice never plays what does not belong to the line | PROVED; TESTED. Test: `a_late_read_makes_a_pause_and_never_a_wrong_sound`, `stopped_and_replaced_at_any_moment` |
| 8.3 | Speech waits at the disc for one piece of another file at most | PROVED; TESTED. Test: `a_room_is_read_beside_the_speech` |
| 8.4 | A line asks the disc once for each 32 KiB of its sound | TESTED. Test: `a_line_asks_the_disc_once_for_each_32_kib_of_sound` |
| 9.1 | Every page that the story opens can be left with the controller | TESTED. Test: `random_presses` |
| 9.2 | What comes out of making a character is valid | TESTED. Test: `attributes_must_add_up`, `random_presses` |
| 9.3 | No press does anything on two pages | TESTED. Test: `held_direction` |
| 9.4 | The menus write nothing outside their memory, and never more quads than the list holds | TESTED. Test: `whatever_the_texts_are`, `more_than_a_list_holds`, `damaged_stories_do_no_harm` |
| 9.5 | A text is broken into lines only when it changes; what is cut has a sign | TESTED. Test: `lines_are_broken_once`, `whatever_the_texts_are` |
| 9.6 | No panel lies over letters drawn before it, and no letter over another in one picture | TESTED. Test: `random_presses` |
| 9.9 | While a card is at work nothing else is asked of it, loading holds the page, and how it ended is said | TESTED. Test: `saving_and_loading` |
| 9.10 | A page that has just come hears CROSS and START only after 0.3 s, and only when they have been up since | TESTED. Test: `a_hurried_press_does_nothing_to_the_page_that_comes`, `answers_and_the_next_page_wait_too`, `tools/hurry.errands` |
| 9.11 | What comes only once is kept by START and then CROSS, after it was shown what is kept; START alone never does it | TESTED. Test: `start_asks_before_it_keeps` |
| 9.12 | On such a page CIRCLE says "start over" and asks first with "No" chosen (nothing when unchanged); Yes puts back what was there when it came, No and CIRCLE leave every choice | TESTED. Test: `circle_puts_back_what_was_there` |
| 9.13 | In making a character every refusal says the next step, for 3 s | TESTED. Test: `a_refusal_says_the_next_step`, `forty_odd_presses_make_no_odd_character` |
| 9.14 | To look different moves neither the view nor the player | TESTED. Test: `to_look_different_moves_nothing` |
| 9.15 | While the looks are chosen the player's body stands beside the list as the choice is, from the front | TESTED, seen in PCSX2. Test: `to_look_different_moves_nothing` |
| 9.16 | Nothing on a page is thinner than two lines, no word lies outside the middle 85% or over another | TESTED on every page. Test: `random_presses` |
| 9.17 | What is read stands at 4.5 : 1 over white and over black, what is out of reach at 3 | TESTED. Test: `what_cannot_be_read_is_refused` |
| 9.18 | While walking at most 12% of the picture is covered, 5% of its middle half beside the label; health that is full goes away | TESTED. Test: `walking_covers_little`, `health_that_is_full_goes_away` |
| 9.19 | A page has at most 1,200 quads and one picture of a thing, which is sent before it is drawn | TESTED. Test: `random_presses` |
| 9.20 | What the menus look like changes no press and nothing that happens | TESTED. Test: `what_the_menus_look_like_changes_nothing` |
| 9.21 | The sign of a quick key is shown when the key helps, and only then (what up takes: 24.17) | TESTED. Test: `quick_keys_are_shown_when_they_help`, `the_quick_key_leaves_what_a_first_recipe_takes` |
| 9.22 | Who uses something up is not told that they gave it away | TESTED. Test: `what_is_used_makes_no_note`, `holding_longer_throws_farther`, `a_lock_is_picked_or_not` |
| 9.23 | A mark of the compass points at what is asked for, or at the first door of the shortest way there; without a way there is no mark | TESTED on 60 towns made by chance, and on the player's disc from everywhere. Test: `the_mark_leads_to_the_first_door_of_the_way`, `a_way_that_is_shut_is_none` |
| 9.24 | Only the task that is followed is marked, and one of its marks is the next thing to do | TESTED. Test: `one_task_is_marked_and_one_mark_counts` |
| 9.25 | What is to be done next has one sign on the compass, larger and brighter than all others; outside the strip it is another one, on the side to turn to; no letter is cut at the end | TESTED for every direction. Test: `one_sign_on_the_compass_counts` |
| 9.26 | A label names what the look passes through, or what it passes by a hand's breadth or over the top of close by; never through a wall, and something is named when something is there | TESTED; counted on the player's disc. Test: `a_shape_keeps_the_box`, `what_is_under_the_cross_is_named`, `who_fights_the_player_is_offered_nothing` |
| 9.27 | What to do next is said before everything that waits, for 5 s; what was picked up is one note | TESTED. Test: `what_to_do_next_is_said_first`, `kept_when_done`, `kept_in_a_talk`, `sum_of_experience`, `done_after_a_press`, `a_hint_rests_before_it_comes_again` |
| 9.28 | The task that is followed stays so until it is over, or the player or a script takes another; a new one is followed by itself only when there is none | TESTED. Test: `what_is_followed_stays_followed` |
| 9.29 | A door says where it leads, or how hard its lock is and what is lacking; SELECT without a book says so | TESTED. Test: `a_door_says_where_it_leads_or_what_it_lacks`, `a_door_that_must_wait_says_so`, `no_book_yet_is_said` |
| 9.30 | The last words said stand above the answers until one is given; both together leave the upper half of the picture free, and the answer under the cursor is whole | TESTED. Test: `the_last_words_stay_above_the_answers`, `the_list_of_answers_moves` |
| 9.31 | The cursor begins at the first answer not given yet, and if all were, at one that ends the talk | TESTED. Test: `the_cursor_begins_where_one_has_not_been`, `cross_alone_says_goodbye` |
| 9.32 | For 1.5 s after a talk CROSS does not speak to the same person again | TESTED. Test: `a_goodbye_is_a_goodbye` |
| 9.33 | On the page of looks the body fills the height on a dark ground, and the right stick turns it all the way round and comes near its face | TESTED, seen in PCSX2. Test: `one_looks_at_oneself_from_all_sides` |
| 9.34 | Every look that can be chosen has a face, hair and colours that belong together: the skin of head and body is one, and never black | undone: only `#[ignore]` test `head_and_body_have_one_skin` (needs the game) |
| 9.35 | A thing has one worth, a weight of 0 is never shown for one that weighs something, and a number agrees with its word | TESTED. Not asked: that a thing has the same worth on every page. Test: `numbers_and_their_things_agree` |
| 9.36 | What is worn or held is marked in a trade and asked about before the last of it is sold | TESTED. Test: `what_one_wears_is_asked_about` |
| 9.37 | A mark that is not set looks empty, under the cursor too; no words lie over the picture of a thing | TESTED on every page. Test: `an_empty_mark_looks_empty`, `random_presses` |
| 9.38 | Our own words promise only what is here | TESTED for the question of the harder way. Not asked: all our other words, which were read once. Test: `a_question_promises_only_what_is_here` |
| 9.40 | From wherever the player can get to they can get to a door again | TESTED on a made-up room; `playcheck traps` for the player's disc: two exceptions. Test: `a_pit_without_a_way_out_is_found` |
| 9.41 | Whatever the player does between two errands, no page is without a way out, nothing stops the game and no law of `watch.h` is broken | TESTED; `playcheck strays` for the player's disc. Test: `who_strays_finds_no_page_without_a_way_out` |
| 9.42 | A quest that is stopped without being completed or failed stays followed and marked while it still has a displayed undone goal | TESTED; `playcheck signs` for the player's disc. Test: `a_stopped_open_quest_stays_followed`, `a_new_task_takes_over_from_a_stopped_one_with_nothing_left`, `one_that_runs_goes_before_one_that_was_stopped` |
| 9.43 | A targetless goal whose placed objects complete it in `ON_HIT` marks each visible un-hit object until hit or hidden | TESTED; `playcheck signs` for the player's disc. Test: `targetless_on_hit_goal_marks_remaining_targets` |
| 9.44 | Choosing a weapon with d-pad left/right while holstered updates HUD rounds/spare immediately (suppressing spare when empty so no false Reload prompt appears) and R1 draws that chosen weapon | TESTED. Test: `holstered_weapon_choice_updates_hud_and_draws_on_r1` |
| 9.46 | Acting notes in curly brackets are stripped from dialogue lines, prompts and topic names by NVForever's rule | TESTED. Test: `acting_notes_in_curly_brackets_are_not_shown`, `dialogue_texts_in_story_file_have_no_acting_notes` |
| 9.47 | Partial traits and perks name which part works; the journal page "You" lists owned traits | TESTED. Test: `a_partial_trait_names_what_works`, `the_you_page_names_chosen_traits`, `long_trait` |
| 9.48 | In talks, the speaker's last line and the answers are told apart without colour alone; in trade, worn and chosen marks have different shapes and stay visible together | TESTED. Test: `question_and_answers_are_told_apart`, `worn_and_chosen_have_different_shapes_in_trade` |
| 9.49 | Truncated note lines end at a word boundary, one experience point is singular, and goal "Done" ranks above hints, messages and pickups without repeating after "Next" | TESTED. Test: `tasks_are_not_cut_in_the_middle_of_a_word`, `one_experience_point_is_singular`, `done_is_not_shown_late_after_next_or_messages`, `kept_when_done`, `kept_in_a_talk`, `sum_of_experience`, `done_after_a_press` |
| 9.50 | The "Talk" label hides while the aimed person speaks in passing (CROSS still talks), and passing speech keeps clear of the label band for either speaker | TESTED. Test: `no_talk_label_over_somebody_who_is_speaking`, `cross_still_talks_while_speaking`, `passing_speech_does_not_overlap_label` |
| 9.51 | In talks the drawn camera dodges third persons blocking the line to the speaker's face and pitches so the face stays clear above the talk plate without altering `g.me` | TESTED. Test: `talk_camera_keeps_speaker_face_clear_of_panel_and_others` |
| 9.52 | Seen from behind, `play_show()` slides `out.camera.eye` forward along `v.ahead` (at most 104 units, bounded by room and solids) past active non-lying people crossing the sight line, keeping the crosshair on the exact shot line and leaving `g.behind.eye` untouched | TESTED. Test: `behind_camera_pulls_in_for_person_in_the_way`, `near_camera_person_hidden_in_behind_view` |
| 9.53 | Muzzle flashes stay compact, translucent, and clear of the crosshair while aiming (player and NPC) | TESTED. Test: `muzzle_flash_keeps_target_visible_while_shooting` |
| 9.60 | The player's arms never come nearer to the cross than 4 dots, with any weapon, in every pose, shot, blow and loading | undone: main claim only `#[ignore]` test `arms_never_cover_the_cross` (needs the game; green on the 28th with 31 weapons and 46 dresses); how it measures is tested by `a_triangle_meets_the_cross_or_not` |
| 9.61 | Arms are in a picture only with a weapon in the hand and from the player's own eyes: never from behind, in a talk or on the loading page; they are drawn however the camera stands, and never together with the player's body | TESTED. Test: `arms_are_there_only_with_a_weapon_and_only_from_the_eyes`, `arms_before_the_eyes_are_drawn_from_everywhere_and_never_beside_their_body` |
| 9.62 | Arms change nothing that the game is decided by: with and without them each step of a walk leaves the same digest | TESTED. Test: `arms_are_there_only_with_a_weapon_and_only_from_the_eyes` |
| 9.63 | Arms and weapon are one: whatever moves one moves the other as much, through shots, sights, the way up and loading | TESTED. Test: `arms_go_where_the_weapon_goes` |
| 9.64 | A file of the player without arms is read as the body that it is, and the engine that finds none shows the weapon alone, as before | TESTED. Test: `hands_lie_behind_the_body_and_a_body_alone_has_none`, `arms_are_there_only_with_a_weapon_and_only_from_the_eyes` |
| 9.65 | Of gloves one is on each hand before the own eyes, and each goes with its hand through blows, guards and the way up | TESTED. Test: `a_glove_is_on_each_hand_before_the_eyes` |
| 10.1 | Nobody walks where the drawn piece of the land has no solids | PROVED; TESTED. Test: `nobody_stands_where_the_land_has_no_ground`, `a_failing_disc_makes_no_hole`, `walking_goes_on_over_an_exchange` |
| 10.2 | A piece is drawn only when all of it is there | PROVED; TESTED. Test: `nobody_stands_where_the_land_has_no_ground`, `a_failing_disc_makes_no_hole`, `walking_goes_on_over_an_exchange` |
| 10.3 | At 230 units a second, and 2.1 MB/s from the disc, 10.1 never holds anybody back | TESTED. Test: `nobody_stands_where_the_land_has_no_ground` |
| 10.4 | A piece far away is drawn as if it lay at the origin; packets made in place are the same packets | PROVED; TESTED. Test: `far_pieces_are_drawn_as_near_ones` |
| 10.5 | Who has no loaded ground is not moved by anything that needs solids, and does not fall | PROVED; TESTED. Test: `nobody_falls_where_no_ground_is_loaded`, `the_kiln_is_lit_in_pieces_too` |
| 10.6 | No stale picture is laid over a new piece, the hands, or the menus (old fade removed) | TESTED. Not asked: the hands and the menus by themselves, only by the test machine's rule for every picture. Test: `law_10_18_exchange_emits_no_fullscreen_overlay` |
| 10.7 | No shot and no look goes through what is not loaded: they end where the solids of the drawn piece do | TESTED. Test: `no_shot_goes_through_what_is_not_loaded` |
| 10.8 | At 99 of 100 places where one can walk outdoors, the drawn ground is within 8 units of what carries | MEASURED for every disc on the land in pieces; on `TERRAIN.DAT`, which is what one sees since 12-31, by hand (`feet`): 7.9 on the fourth candidate of 0.1.0. Test: `the_drawn_ground_is_told_from_what_carries`, `what_is_drawn_is_told_from_what_carries` |
| 10.9 | A packed piece comes whole or is refused, and nothing outside of its memory is touched | TESTED. Test: `a_packed_piece_comes_whole_or_not_at_all` |
| 10.10 | Who is on the way to somewhere comes, though no ground is loaded where they are | TESTED. Test: `who_has_no_ground_comes_all_the_same` |
| 10.11 | Wherever one may stand outdoors, a save made there can be loaded, and one stands there again | TESTED. Test: `who_saves_beyond_the_last_square_can_go_on` |
| 10.12 | Who follows or accompanies somebody keeps near them, wherever these go and however far away the player is | TESTED. Test: `who_accompanies_somebody_stays_with_them` |
| 10.13 | Whoever comes into a room or leaves it takes a door from which the walking map leads on, when there is one; and who follows somebody unseen is where that one is | TESTED. Test: `who_comes_in_takes_a_door_they_get_on_from`, `who_follows_out_of_sight_stands_beside_the_other` |
| 10.14 | At a border in the town a tree, bush, post, house or rock nearer than 2,000 units is a whole thing with both pieces or with neither: what is not has at most 1,000 dots a border, all around, in the mean of the 78 borders of the town and of the way to both fights; and it looks small from there | MEASURED (`outdoors things`: 892, it was 7,490); TESTED. Test: `what_changes_at_a_border_looks_small_from_there`, `a_tree_out_of_nothing_is_told_from_an_edge_that_moves` |
| 10.15 | Waiting for a better moment never breaks 10.1 or 10.3, even with failing reads and at 2.1 MB/s | TESTED. Test: `nobody_stands_where_the_land_has_no_ground`, `a_failing_disc_makes_no_hole` |
| 10.16 | All 28 lists come to the same digest without the old fade (removed) | MEASURED. Not asked: the comparison itself, made once when it was built; since then a release asks whether the lists end as the last time. Test: `tools/ends.py` |
| 10.17 | No picture is late because of how the land changes from one square to the next, and no shadow of the last picture is shown (old fade removed) | MEASURED in PCSX2 on the candidates of 0.1.0 since 31 December: no late picture in the lesson and in both fights, loading at doors aside. Not asked: a console, whose drive nobody has timed. Test: `tools/playthrough.py` |
| 10.18 | At an exchange the mean light changes by less than 1 of 255 beyond what the walk itself changes, and the lower half of the picture is dot for dot what it is without a fade | MEASURED (`0.000` delta, `0` lower-half changed pixels, `0` HUD ghost vs `-1.24..-4.29` D3D12 / `-3.49` SW; old fade removed). Test: `tools/walk.errands`, `law_10_18_exchange_emits_no_fullscreen_overlay` |
| 10.20 | Who comes to the end of the land is told so in one plain sentence of ours; they do not fall, do not stick and see no hole, and a save made right there can be loaded there | TESTED at the end of a land cut off in the open. Test: `the_border_says_so_and_holds_nobody`, `slow_disc_hold_inside_map_is_not_a_border_note`, `along_the_border_one_goes_on`, `beyond_the_border_one_is_still_on_the_disc` |
| 10.21 | A door to a place that is not on the disc says so when it is looked at and when it is used, stays closed, and saving and loading in front of it work | TESTED. Test: `off_disc_door_says_so_without_opening_and_saves` |
| 10.22 | What is found on somebody once they are dead lies in no list before that body's belongings change, and is there to take | TESTED for the engine; who has what comes with the land round the town. Test: `the_dead_have_what_is_found_on_them` |
| 10.23 | When one of the story's lists of fixed length is full, nothing is lost: what does not fit is not taken, stays where it was, and the player is told | TESTED. Test: `full_held_list_never_drops_player_or_world_items_silently` |
| 10.24 | The opening stays unharmed (both sides of the town fight, saving, compass marks, 28 digests) and saves stay within 64 KiB with zero faults on extended walks | MEASURED in PCSX2 on the candidates of 0.1.0: the lesson and both fights to their ends, and three ways of saving and loading. Not asked: marks on the compass, seen by eye. Test: `tools/ends.py`, `tools/playthrough.py` |
| 10.46 | N1 to N9: of more people than bodies nobody is there twice, comes back alive, disappears near and before one's eyes, or gets well; who fights has a body although nobody looks away, one given back is free, whoever stays near gets one at last, and who comes near in front has one before | MODEL `proofs/tla/Bodies.tla`; TESTED with 16 people and 11 bodies; MEASURED on ten lists. Test: `n1_nobody_is_there_twice`, `n2_nobody_who_is_dead_comes_back_alive`, `n3_nobody_disappears_while_seen`, `n4_hurt_stays_hurt`, `n5_who_fights_has_a_body`, `n6_a_body_given_back_is_free`, `n7_whoever_stays_near_gets_one_at_last`, `n8_who_fights_gets_a_body_though_nobody_looks_away`, `n9_who_comes_near_in_front_has_a_body_before` |
| 10.47 | Whom a script has just sent is on the way when the player comes in, not there already; after hours of rest they are there | TESTED. Test: `who_was_just_sent_is_on_the_way`, `an_hour_brings_whom_a_script_has_sent` |
| 10.48 | Who has done what a script ordered stays with it for 14.4 s, then goes about their own; ordered again meanwhile, it is done again | TESTED. Test: `an_order_that_is_done_holds_for_a_while`, `an_order_given_again_is_done_again` |
| 10.49 | Who travels and is seen by nobody arrives all the same, to the last step, and is done with it | TESTED. Test: `who_travels_unseen_arrives` |
| 10.50 | The sky is one picture from the horizon to the top: in every direction one sees what was made for that direction, within one degree, also where two triangles or the two halves meet | TESTED in 20,000 directions spread evenly over the dome. Test: `the_sky_is_whole_right_up_to_the_top`, `the_dome_is_closed_and_each_half_has_its_picture_once` |
| 11.1 | A hit costs what NVForever's rules say, to rounding | TESTED, 10,000 hits and shots. Test: `ten_thousand_hits_and_shots_are_as_nvforevers` |
| 11.2 | No hit gives health back; what nothing can hurt loses none | TESTED. Test: `no_hit_gives_health_back` |
| 11.3 | No shot leaves its cone | TESTED. Test: `no_shot_leaves_its_cone` |
| 11.4 | Rounds never fall below none; no more are in the gun than there are, except while an open page holds the world still | TESTED. Test: `a_fight_with_any_input_keeps_the_laws` |
| 11.5 | Nobody fights somebody dead, and the dead fight nobody, after one thought of everybody (16 pictures) | TESTED. Test: `a_fight_with_any_input_keeps_the_laws` |
| 11.6 | Who fights stops within 14 s and a thought when the other is out of sight, at once when a door lies between | TESTED. Not asked: "at once" behind a door: the test allows the same 15.5 s there. Test: `a_fight_ends_when_the_other_is_gone`, `who_is_not_seen_is_given_up` |
| 11.7 | The player who dies is back at the last calm moment within 2.6 s, alive | TESTED. Test: `a_fight_with_any_input_keeps_the_laws` |
| 11.8 | No shot goes through a wall of the room | TESTED, 60,000 lines. Test: `no_shot_goes_through_a_wall` |
| 11.9 | What a fight comes to does not hang on the length of a picture | TESTED at 4 lengths. Test: `the_hunt_ends_the_same_at_any_speed` |
| 11.10 | A shot begins at the player's head and goes to what lies under the cross, also when the player is seen from behind | TESTED. Test: `a_shot_goes_to_what_lies_under_the_cross` |
| 11.11 | A weapon changed for another and back has as many rounds in it as before | TESTED. Test: `a_change_of_weapons_loads_none`, `a_save_knows_what_is_in_each_weapon` |
| 11.12 | Nobody sees through a closed door, and no animal goes through one or opens it | TESTED. Test: `a_closed_door_hides_and_keeps_animals_out` |
| 11.13 | The dead lie on the slope of the ground under them | TESTED at 5 slopes. Test: `the_dead_lie_on_the_slope` |
| 11.14 | A shot meets the skin as the animation has it, and what is left out for speed would not have been met | TESTED. Test: `a_shot_meets_the_skin_that_is_seen` |
| 11.15 | How well somebody is noticed is within 0.01 of NVForever's value | TESTED, 10,000 cases. Test: `ten_thousand_are_noticed_as_nvforever_says` |
| 11.16 | A hit from hiding is one of a player who crouches, on somebody who does not know of them | TESTED. Test: `who_creeps_up_from_behind_strikes_from_hiding`, `a_shot_from_hiding_needs_both` |
| 11.17 | Who crouches is as slow as the setting says, and the button brings them up again | TESTED. Test: `the_button_makes_the_player_crouch_and_stand` |
| 11.18 | Who has a gun shoots with it, no faster than it can and never more than it holds; nothing but a hit costs the player anything | TESTED. Test: `who_has_a_gun_shoots`, `who_has_a_gun_shoots_at_who_runs_round_them` |
| 11.19 | A shot of somebody else meets the player where the body is, standing or crouching, unless something stands before | TESTED, 40,000 lines. Test: `a_shot_meets_the_player_where_they_stand` |
| 11.20 | Who was hurt flees when their health times what they do is less than so much of the other's | TESTED at 5 grades of courage. Test: `the_weaker_flee` |
| 11.21 | What a blow costs who has their guard up, and from where it helps, is what NVForever says | TESTED, 10,000 cases. Test: `ten_thousand_guarded_blows_are_as_nvforevers` |
| 11.22 | Who has their guard up does not strike, and who strikes has it down | TESTED. Test: `a_guard_and_a_blow_exclude_each_other` |
| 11.23 | A guard stops blows from in front only: shots, and blows from behind, cost all | TESTED. Test: `a_guard_helps_against_blows_from_in_front_only` |
| 11.24 | Others guard themselves as the file says of their way of fighting, only against who strikes, and no animal does | TESTED. Test: `others_guard_themselves_as_the_file_says`, `no_animal_guards_itself` |
| 11.25 | Who was stopped by a guard does not strike again for a second; the player may | TESTED. Test: `who_is_stopped_by_a_guard_takes_a_second` |
| 11.26 | Nothing that is thrown gets through a wall, a floor or a closed door, and what comes to rest lies inside | TESTED, 10,200 throws. Test: `nothing_thrown_gets_through_a_wall`, `a_closed_gate_shields_and_everybody_hears_it` |
| 11.27 | It flies on the parabola of its record, however long the pictures are | TESTED. Test: `it_flies_on_a_parabola`, `it_flies_as_nvforever_has_it` |
| 11.28 | What a blast costs, at each distance and through armour, is what NVForever says | TESTED, 10,000 cases. Test: `ten_thousand_blasts_and_fuses_are_as_nvforevers` |
| 11.29 | A blast hurts everybody whom it reaches, who threw it too, and nobody behind a wall; it is heard also when who threw it is gone | TESTED. Test: `walls_and_doors_shield_from_a_blast`, `a_blast_reaches_the_head_alone`, `a_burst_is_heard_when_who_threw_it_is_gone` |
| 11.30 | A fuse counts from the throw. A mine waits until it lies and somebody comes near who did not lay it; the dead set off nothing | TESTED. Test: `fuses_and_what_waits` |
| 11.31 | A throw takes one from the belongings, and it is not lost: it has burst, broken, or lies there, is taken up again, or is with the player after saving or in the next room | TESTED. Test: `nothing_thrown_is_lost` |
| 11.32 | Others throw only what is in their hand, when their way of fighting allows it, at who is seen and neither too near nor too far, and not where it would catch a friend | TESTED. Not asked: "at who is seen", and that nobody throws from too far. Test: `others_throw_only_when_it_makes_sense` |
| 11.33 | No shot is begun with a friend, a wall or a thing in its line, and who cannot shoot goes to where they can | TESTED; MEASURED with the game's own. Test: `nobody_shoots_through_a_friend`, `nobody_shoots_into_a_wall` |
| 11.34 | Who shoots does not stay in one place in the open while there is another beside it, and hides between shots when their way of fighting says so and there is cover | TESTED; MEASURED. Test: `who_shoots_uses_cover` |
| 11.35 | Of one side no two go to places within 130 units of each other to shoot; within 110 when they have not shot for 2.5 s | TESTED; MEASURED. Not asked: the distances of 130 and 110, only that two are seldom close. Test: `three_do_not_stand_in_a_heap` |
| 11.36 | Who comes nearer to shoot stops on the way for shots, when they see their enemy within the reach of their gun | TESTED; MEASURED. Test: `who_comes_shoots_on_the_way` |
| 11.37 | Who has cover loads behind it | TESTED. Test: `who_shoots_uses_cover` |
| 11.38 | Those who fight with guns ask for no more than 24 lines through the solids in a step, all together | TESTED; MEASURED. Test: `the_lines_of_a_picture_are_counted` |
| 11.39 | Whoever is a friend or an ally of who hits them turns on them only after more hits than the settings allow, in a fight or out of one; a hit counts when it comes at least `FRIEND_HIT_APART` after the last that counted, and for `FRIEND_HIT_LASTS`; the player's and those of the player's mates are counted apart, and no other's count | TESTED; MEASURED. Test: `friends_let_some_hits_pass` |
| 11.40 | Who is nobody's friend and fights somebody else does not turn on the player for a stray hit while somebody else fights the player | TESTED. Test: `a_stray_hit_is_no_new_enemy` |
| 11.41 | Who is on the way to a place to shoot from, or to cover, and has not shot for 2 s, stops there for a shot when their line is free | TESTED; MEASURED. Test: `the_way_to_a_place_does_not_keep_the_gun_silent` |
| 11.42 | When a wall hides the chest of their enemy and not the head, they aim at the head | TESTED. Test: `over_a_wall_the_head_is_the_aim` |
| 11.43 | Of the weapons of its body a creature uses the one that NVForever would: by how far away the enemy is, never within its own blast, with a turn for another when one is empty | TESTED, 100,000 choices beside NVForever. Test: `a_hundred_thousand_choices_among_grown_weapons_are_as_nvforevers` |
| 11.44 | What a gun shoots that bursts flies in an arc like what is thrown, hurts whoever is near where it hits, and is not shot where that is a friend | TESTED. Test: `what_the_players_gun_shoots_bursts`, `what_bursts_is_for_who_is_far_away` |
| 11.45 | A hit by somebody else does not turn who fights, for however many bite in turn, unless law 11.46 does; but a hit by the player or their mates turns who had nothing against them | TESTED. Test: `between_two_who_bite_one_still_shoots`, `a_stray_hit_is_no_new_enemy` |
| 11.46 | Who fights leaves an enemy in sight for another when NVForever does: for the best noticed of those they would fight or who fight them, if that one is noticed more than 50 better, and in the first 5 s only if also nearer than half as far | TESTED, 100,000 choices beside NVForever; MEASURED. Test: `a_hundred_thousand_fighters_choose_their_enemy_as_nvforevers` |
| 11.47 | Who strikes gets at somebody who stands beside the map of the walking, where a body gets to on foot | TESTED. Test: `who_strikes_goes_on_where_the_map_ends` |
| 11.48 | What is seen of a blast is only looked at: it takes no number of chance and changes nothing. It is as large as it does harm, up to an end; it flashes with the first picture, burns for less than a second, and is gone after 3.2. All of two blasts cover the picture at most seven times, from however near | TESTED. Test: `a_blast_never_asks_too_much_of_the_console`, `a_blast_flashes_burns_smokes_and_is_gone`, `what_does_more_harm_is_larger`, `a_third_blast_takes_the_place_of_the_oldest`, `the_same_blast_looks_the_same_however_the_time_is_cut` |
| 12.1 | What had begun, or was done, before the moment that one comes back to does not begin again and is not done again; what begins just after it begins | TESTED. Test: `who_comes_back_onto_the_tile_did_not_step_on_it_again`, `a_plan_that_is_done_is_not_done_again` |
| 12.2 | A game that was saved, and gone on with after a new start, comes to the same end | TESTED at every picture at which one can save, in Kilnlight and the opening; PCSX2. Test: `a_saved_game_comes_to_the_same_end`, `one_save_at_any_moment_leads_to_the_same_end` |
| 12.3 | What is loaded is what was saved | TESTED. Test: `a_saved_game_comes_to_the_same_end` |
| 12.4 | No save is taken that is damaged, cut short, made of two, or of another story | TESTED. Test: `no_damaged_save_is_good`, `the_right_card_and_the_right_word` |
| 12.5 | Wherever the power goes while a game is saved, the last save or the new one is there | TESTED at 18,840 places. Test: `a_good_save_survives_every_cut` |
| 12.6 | After "saved" it is the new one; a card that is too full is left as it was | TESTED; PCSX2. Test: `a_card_that_is_too_full_is_left_as_it_is`, `a_good_save_survives_every_cut` |
| 12.7 | A card that comes or goes in between costs no good save, and what is loaded is the newest of a card that was there | TESTED. Test: `cards_come_and_go`, `cards_come_and_go_while_one_loads` |
| 12.8 | "Saved" is said only when the whole save has been read back from the card that is there | TESTED. Test: `a_good_save_survives_every_cut`, `cards_come_and_go` |
| 12.9 | A card that serves is found in either slot, the last save is the newest wherever it is, and what is wrong is said | TESTED; PCSX2. Test: `where_a_save_goes_and_which_number_it_gets`, `what_is_wrong_with_a_card_is_said`, `the_right_card_and_the_right_word` |
| 12.10 | All this with the buttons alone | TESTED at 19 places; PCSX2. Test: `saved_and_loaded_with_the_buttons`, `a_new_card_with_the_buttons` |
| 12.11 | One can save only when nothing goes on that a save does not hold | TESTED. Test: `one_saves_only_in_a_calm_moment`, `nobody_saves_while_a_lock_is_picked`, `nobody_saves_with_the_book_open` |
| 12.20 | Only a card on which nothing at all was found is offered for formatting; only a yes formats it, "no" stands first, and right before it is asked whether it is still that card | TESTED; PCSX2. Test: `only_an_empty_card_is_offered`, `nobody_formats_another_card` |
| 12.21 | Formatting that is cut off anywhere costs no save, and the card is offered again; when it is done, the save that was wanted is on it | TESTED; PCSX2, but not the cut. Test: `a_new_card_is_formatted_and_saved_to`, `nothing_is_formatted_without_a_yes` |
| 12.22 | What is wrong with a card is said as it is, with what to do: none, not for this console, cannot be read, not formatted, full and how much is missing, taken out, not to be written or formatted | TESTED; PCSX2, but not one taken out or protected. Test: `what_is_wrong_with_a_card_is_said`, `every_page_of_the_cards` |
| 12.23 | Before a save by hand is written the page shows the saves on the card and which one is replaced; nothing else is replaced than that | TESTED; PCSX2. Test: `only_what_was_shown_is_replaced` |
| 12.24 | The page of loading shows every good save of both cards, the newest first; the one that is chosen is loaded, or none | TESTED; PCSX2. Test: `the_save_that_was_chosen_is_loaded` |
| 12.25 | Who dies after a save by hand comes back to it or to a later moment | TESTED; PCSX2. Test: `who_dies_after_a_save_by_hand_is_back_at_it` |
| 12.26 | After death it is said, for 5 s at least, that one died and where one is back; then loading works from the page | TESTED; PCSX2. Test: `death_is_told`, `who_dies_after_a_save_by_hand_is_back_at_it` |
| 12.27 | Only active loaded living enemies (`!waits`, visible, not `DEAD`/`GHOST`/`ASLEEP`, health > 0) block saving; shooting and running attackers always do | TESTED. Test: `inactive_or_unloaded_enemies_do_not_block_saving`, `nobody_saves_while_somebody_shoots_at_them`, `nobody_saves_while_somebody_runs_at_them` |
| 12.28 | Who runs away from the player keeps them from saving for 20 s after the fight began and after their last blow, and no longer, though they stay an enemy and see the player | TESTED. Test: `who_runs_away_keeps_nobody_from_saving` |
| 12.29 | Who dies after loading, or in a new game, before there was a calm moment, is back at what was loaded, or begins again | TESTED. Test: `who_dies_right_after_loading_is_back_at_it`, `who_dies_before_any_calm_moment_begins_again` |
| 12.30 | A whole save of another version is called that and not damaged; a new save takes its place only when there is no free or damaged one, and only after the player has seen it | TESTED. Test: `a_save_of_another_version_is_named`, `the_release_and_its_saves_are_written_down` |
| 12.31 | Of two saves of another version the older one is replaced | TESTED. Test: `of_two_saves_of_another_version_the_older_goes_first` |
| 12.32 | Who comes back after dying has at least a quarter of their health, also when the last calm moment was one right after a fight | TESTED. Test: `who_was_nearly_dead_is_back_with_a_quarter_of_the_health` |
| 12.33 | What was still to take of the health of whoever died is over when they come back; the rest of what works in them goes on as it was in the calm moment | TESTED. Test: `who_died_of_slow_harm_does_not_die_of_it_again` |
| 12.34 | Who is marked as dead is dead, whatever their health says: a level gained in the moment of death gives health, and they are taken back all the same | TESTED in the same picture, in the next and twenty pictures later. Test: `a_level_gained_in_death_keeps_nobody_from_coming_back` |
| 13.1 | Making takes and gives what the recipe says, all of it or nothing | TESTED, 20,000 times. Test: `making_takes_and_gives_what_the_recipe_says`, `a_glaze_that_finds_no_place_costs_nothing` |
| 13.2 | What can be made is what skill and belongings allow; the page shows what the place and the story allow | TESTED. Test: `a_bench_shows_what_can_be_made_there` |
| 13.3 | A door or a machine that is destroyed is used by nobody, a thing that is destroyed is taken by nobody until a script gives it free | TESTED. Test: `reeds_are_picked_once`, `what_a_script_holds_fast_is_not_taken` |
| 13.4 | A script measures how far two people are apart, whichever squares of a land they have walked to | TESTED. Test: `everybody_is_in_the_square_where_they_stand` |
| 13.5 | Whoever can go in through a door can come out: its two sides have one lock, unless the game's files give each its own | TESTED. Test: `both_sides_of_a_door_have_one_lock`, `locks_are_checked` |
| 13.6 | Who may not walk uses nothing either, so nobody leaves the script that will give the walking back | TESTED. Test: `who_may_not_walk_uses_nothing` |
| 13.7 | Who was sent to talk with the player is done once they talked, whoever began | TESTED. Test: `a_talk_is_a_talk_whoever_begins_it` |
| 13.8 | Who patrols comes to every point of the way, and does what is done there at each arrival | TESTED in Kilnlight. Test: `a_point_on_the_way_does_its_part_at_each_arrival` |
| 13.9 | A trap on the ground can be looked at and used from beside it, and catches who steps into what is seen of it | TESTED in Kilnlight; with the game. Test: `a_trap_is_seen_and_used_and_catches_who_walks_into_it` |
| 13.10 | What people think of the player after any deeds, and what a script reads of it, is as NVForever has it | TESTED, 12,000 deeds. Test: `ten_thousand_deeds_count_as_nvforevers` |
| 13.11 | The player is in a region when NVForever says so, and never indoors | TESTED, 10,000 places. Test: `ten_thousand_places_are_in_a_region_as_nvforevers` |
| 13.12 | What was picked is whole again when one comes back after three days or more, as in NVForever, and neither before nor under one's eyes | TESTED, over a save too. Test: `picked_plants_grow_again_while_one_is_away` |
| 13.13 | A thing's script hears once of each time that somebody comes by it, in whichever way, and no call of scripts goes on for ever | TESTED. Test: `a_thing_hears_once_when_somebody_comes_by_it`, `what_is_taken_out_of_a_chest_hears_of_it`, `what_a_taken_thing_brings_is_heard_of_too` |
| 13.14 | When two people talk with each other, what a line leads on to is said by the other; it ends after 12 lines at the latest, and when one is gone or the player talks to one | TESTED. Test: `two_people_talk_by_turns`, `a_talk_of_two_ends_when_one_is_gone` |
| 13.15 | A weapon with a script of its own hears of each hit with it, after whom it hit | TESTED. Test: `a_weapon_hears_whom_it_hit`, `a_weapon_can_ask_whom_it_hit` |
| 13.16 | Who is in which group, and with which rank, is what a script said last, or else the file | TESTED. Test: `groups_and_ranks_are_what_was_said_last` |
| 13.17 | Who sits down or gets up is seen to go there, and no part of them jumps | TESTED. Test: `nobody_jumps_onto_a_chair` |
| 14.1 | No recording lies outside the memory of its bank, and both banks together leave speech alone | PROVED for a file that `bank_open` and `bank_take` let through; TESTED. Test: `a_bank_never_goes_past_its_memory` |
| 14.2 | A file that breaks a rule of its format is refused | TESTED, 27 rules, 18 for loops and sources, 6,000 damages. Test: `every_rule_of_the_file_is_checked`, `damaged_files_are_refused_or_harmless` |
| 14.3 | A voice belongs to one sound until it ends or another begins on it anew | TESTED. Test: `a_voice_belongs_to_one_sound_at_a_time` |
| 14.4 | When voices run out, the loud and near keep theirs and the quiet and far give way | TESTED. Test: `loud_and_near_comes_before_quiet_and_far`, `voices_go_to_what_matters` |
| 14.5 | Who leaves a room hears nothing of its bank any more, and what is heard everywhere goes on | TESTED. Test: `who_leaves_a_room_hears_nothing_of_it_any_more`, `who_leaves_a_room_hears_no_loop_of_it` |
| 14.6 | What happens is told once, by who does it | TESTED in Kilnlight. Test: `what_happens_is_told_once`, `who_stands_still_is_not_heard` |
| 14.7 | A loop begins at nothing and ends at nothing, never changes its loudness at once, and comes round without a step in its wave | TESTED: ten minutes among 40 loops; four rates. Test: `loops_begin_and_end_without_a_click`, `a_loop_comes_round_without_a_click` |
| 14.8 | The loudest three loops near by have the voices, one for each sound, and do not go to and fro between two as loud | TESTED. Test: `the_loudest_loops_have_the_voices` |
| 14.9 | What stands somewhere is heard by itself only while the story has it there | TESTED, in Kilnlight too. Test: `what_is_gone_is_heard_no_more_and_all_give_way_to_speech` |
| 14.10 | What is heard now and then is as often as the game says, and never has more than four voices | TESTED. Test: `now_and_then_is_as_often_as_said_and_never_much_at_once` |
| 14.11 | Loops give way while somebody speaks | TESTED. Test: `what_is_gone_is_heard_no_more_and_all_give_way_to_speech` |
| 14.12 | Speech and music never use each other's memory, in the SPU2 or in main memory, and each is heard whole | TESTED. Test: `speech_and_music_keep_to_their_own_memory` |
| 14.13 | Music never delays a line, a room or a piece of the land by more than the one read of 34 KiB that has begun | TESTED. Test: `music_never_makes_anybody_wait_for_more_than_one_piece` |
| 14.14 | Music never stops, starts or changes at once: a change of place, another piece, or a disc that is too slow makes it fade first | TESTED. Test: `music_that_comes_too_late_goes_down_and_comes_back`, `a_change_of_place_fades_and_does_not_cut`, `music_survives_a_six_second_file_read_without_starving` |
| 14.15 | What is heard belongs to where one is: the spot one is deepest in, its layers by nearness, another piece while there is a fight | TESTED. Test: `what_belongs_where` |
| 14.16 | The row for music changes music only, the row for effects effects and loops only; speech stays as it is | TESTED. Test: `the_options_change_what_they_say_and_speech_is_always_the_same` |
| 14.17 | Damaged lists or pieces of music are refused before anything is played from them | TESTED. Test: `bad_lists_are_refused` |
| 14.18 | Every weapon that is swung, long ones too, has the sound of a blow, and only what shoots has the sounds of a gun | TESTED. Test: `what_is_swung_is_not_taken_for_a_gun` |
| 15.1 | What is taken out of a room's picture is gone from it, and no other corner has changed | TESTED. Test: `what_is_taken_out_of_a_picture_is_gone_and_nothing_else`, `what_is_taken_is_gone_and_stays_gone` |
| 15.2 | It stays gone after leaving and coming back and after loading a save; after loading an older one it is there again | TESTED. Test: `what_is_taken_is_gone_and_stays_gone`, `a_picture_is_as_the_story_whatever_moment_one_goes_to` |
| 15.3 | It is gone from every piece of the land that shows it, however the piece lies in memory | TESTED. Test: `it_is_gone_from_every_piece_of_the_land` |
| 16.1 | A trade makes and loses nothing: of every thing, and of the money, both sides together have as many after it as before | TESTED, 20,000 times. Test: `nothing_is_made_or_lost_by_trading` |
| 16.2 | It is done as a whole or not at all, and only with the seller whose page is open | TESTED. Test: `only_with_the_seller_who_shows_it`, `a_full_list_refuses_the_whole_trade` |
| 16.3 | Nobody pays more than they have; for a sale dearer than that the player gets what is there | TESTED. Test: `nothing_is_made_or_lost_by_trading` |
| 16.4 | Only what the seller deals in is bought, only what can be sold is sold, and what is worn is taken off first | TESTED. Test: `what_is_worn_is_taken_off_first`, `a_worn_thing_is_sold_last_and_stays_worn`, `nothing_is_made_or_lost_by_trading` |
| 16.5 | A seller's chest is filled again twice a week, no other one, and it is then as it was in the beginning | TESTED. Test: `the_chest_is_filled_again_twice_a_week`, `a_chest_that_does_not_refill_stays_empty` |
| 16.6 | Prices and what a trade comes to are NVForever's | TESTED, 10,000 trades. Test: `ten_thousand_prices_are_as_nvforevers`, `prices_follow_the_skill` |
| 16.7 | What is put on takes off exactly what shares at least one of the twenty places with it, nothing else, whatever was worn before: from the page, by a script and by a trade | TESTED: 720 orders, all 20 × 20 pairs and 20,000 pairs of random sets. Test: `a_hat_and_a_coat_are_worn_together_in_every_order`, `all_pairs_of_places_and_random_sets_follow_the_rule`, `scripts_that_put_on_or_ask_keep_to_the_rule`, `a_worn_hat_is_sold_and_the_coat_stays_on`, `the_kiln_cap_goes_from_the_floor_on_the_head_from_the_book` |
| 16.8 | What is worn at once never shares a place, whoever wears it. Who is not the player is dressed from their list one thing at each place, the best first; with a head comes off what is on it and only that | TESTED: all 20 × 20 pairs of places and 20,000 random sets. Test: `a_hat_and_a_coat_are_worn_together_in_every_order`, `who_is_not_the_player_wears_one_thing_at_each_place`, `a_hat_comes_off_with_the_head`, `with_a_head_come_off_the_places_on_it_and_only_those` |
| 16.9 | Protection counts each thing that is worn once, at all twenty places, for the player and for anybody else; a blow wears each of them; a save keeps what is worn and never the places | TESTED. Test: `protection_counts_each_thing_worn_once`, `a_hit_wears_the_hat_and_the_coat_keeps_counting`, `a_hit_wears_all_twenty_things_that_cover`, `a_save_keeps_what_is_worn_and_never_the_places`, `the_whole_story_ends_with_the_cap_on_and_a_save_keeps_it` |
| 17.1 | What a picture is drawn from does not change before it is drawn | TESTED; watched in PCSX2. Test: `a_picture_leaves_the_last_one_alone` |
| 17.2 | Each picture is as if it were the only one | TESTED. Test: `a_picture_leaves_the_last_one_alone` |
| 17.3 | No picture is late while making one and drawing one each take less than 95% of its time | PROVED, if both together grow by at most 5% of it from one to the next; TESTED, 2,400,000 pictures. Test: `both_have_the_whole_time_of_a_picture` |
| 17.4 | Pictures are made ahead only while there would be too little time otherwise, and not to and fro | TESTED. Test: `nobody_waits_longer_than_needed` |
| 18.1 | A corner in a file is at most half a step from where the converter had it, and its texture and colour are as they were | TESTED, 300 heaps of 60 corners. Test: `corners_stay_within_half_a_step_and_together` |
| 18.2 | A corner that several batches of a room have is one number in all of them, on VU1 and in the cutter: no gap opens | TESTED; the VIF's and VU1's part: bit for bit in `test_world_vsm.py`. Test: `corners_stay_within_half_a_step_and_together`, `tools/test_world_vsm.py` |
| 18.3 | What is painted from the packets is what the PC paints from the file | undone: no automated test compares painted VU1 packets against PC paint |
| 18.4 | A file gives no order to the VIF or the GS, and writing the orders changes nothing that was checked | PROVED; TESTED. Test: `packets_fit`, `accepted_files_are_read_within_their_bounds` |
| 18.5 | A solid is at most half a step from where the game has it, and solids that touched at a corner still do; nobody falls through or walks out where the old ones held | TESTED. Test: `solids_keep_their_places`, `nobody_leaves_a_closed_room`, `nobody_falls_through_a_steep_wall` |
| 19.1 | With the mouth shut, the eyes open, the head straight and no act every point is where the animation has it, bit for bit | TESTED. Test: `a_face_at_rest_is_where_it_always_was` |
| 19.2 | A mouth and lids move only the points of the face's table, as far as that says | TESTED. Test: `a_face_moves_as_far_as_its_table_says_and_nothing_else_does` |
| 19.3 | Whatever face, head and hands do, no point leaves the ball by which people are left out of the picture | PROVED, TESTED. Test: `whatever_face_and_head_do_nothing_leaves_the_extent` |
| 19.4 | A head turns no farther than its limits, and it does look at whom it means | TESTED. Test: `a_head_keeps_its_limits_and_its_pace_wherever_the_player_is`, `a_head_ends_up_looking_at_the_player_and_the_neck_takes_its_share`, `who_lies_turns_no_head` |
| 19.5 | A head never jumps, also when the animation changes, and is never faster than 240 degrees a second | TESTED. Test: `a_head_keeps_its_limits_and_its_pace_wherever_the_player_is`, `a_head_stays_over_one_shoulder` |
| 19.6 | A damaged table of a face or of a neck is refused | TESTED. Test: `a_damaged_face_is_refused` |
| 19.7 | What happens in the story does not depend on faces, heads and hands | TESTED; the four lists of errands. Test: `the_story_does_not_depend_on_what_faces_do` |
| 19.8 | People look at who comes near them | TESTED. Test: `people_look_at_who_comes_near` |
| 19.9 | Eyes close every 1.5 to 5 seconds, not all at once | TESTED. Test: `eyes_close_now_and_then_and_not_all_together` |
| 19.10 | Only who speaks opens the mouth, as far as the line is loud | TESTED. Test: `only_who_speaks_opens_the_mouth` |
| 19.11 | An act begins, passes into another and ends without a jump | TESTED. Test: `one_turn_passes_into_another_by_the_short_way` |
| 19.12 | A damaged table of acts is refused | TESTED. Test: `a_damaged_file_of_acts_is_refused` |
| 19.13 | The same person of the same game gives the same file, to the last bit, however often it is converted | TESTED on a made-up face; two people of the game four times each. Test: `a_face_is_found_the_same_each_time` |
| 19.14 | What metal reflects is in its picture: the surroundings it names, on average over all sides, where its mask is bright, or the alpha of its bumps if it has none, times its strength; not on what is mixed with what is behind it. The picture of a weapon has an average of 40 of 255, or 1.7 times its own if that is less | TESTED on made-up pictures; seven weapons of the game measured. Test: `metal_shows_what_is_around_it`, `a_weapon_can_be_told_apart` |
| 19.15 | In every look that can be chosen the player's body is whole: each part keeps triangles, stays near the game's model and has no holes, by the limits in `format/actor.md`. A thing that touches no other part gives up its triangles without the body losing any, and the neck keeps the points of the head | undone: main claim only `#[ignore]` test `every_look_of_the_player_is_whole` (needs the game); secondary clauses tested by `what_touches_nothing_is_a_thing_and_gives_up_its_own`, `a_neck_keeps_the_points_of_the_head` |
| 19.16 | A standing hair shell stays painted onto the scalp without pruning flat triangles, leaving non-shell hair unchanged | TESTED. Test: `a_standing_hair_shell_stays_off_the_face_and_neck`, `a_hair_shell_is_not_pruned_to_nothing` |
| 19.17 | Each player look file holds a `WARD` v1 container with bare underwear and every obtainable opening body armour, validated before writing a disc | TESTED. Test: `ward_packs_selects_falls_back_and_passes_plain_actr`, `ward_rejects_bad_containers`, `reachable_body_armour_is_packed_into_player_me`, `check_looks_complete_refuses_missing_armour_or_bad_entry` |
| 19.18 | Outdoor named dialogue speakers, people or machines, use bodies of 1,000 and 1,200 triangles while other outdoor bodies stay at 600; what shines on such a machine has a sheet of 128x128 of its own | TESTED. Test: `outdoor_talkers_picks_everybody_who_speaks_by_name` |
| 19.19 | Dead people with `ANIMATION_LIE` use it, and dead people and creatures rest flush on flat ground, slopes, and stair edges without sinking | TESTED. Test: `dead_people_lie_relaxed_and_on_the_ground`, `dead_creatures_do_not_sink_into_the_ground`, `seated_person_killed_in_one_shot_lies_on_the_floor`, `the_dead_lie_on_the_slope`, `seated_death_with_ragdoll_leaves_chair_head_under_60` |
| 19.20 | Standing speakers turn to face the player quickly when a talk starts; seated speakers turn their head toward the player | TESTED. Test: `speaker_turns_to_player_and_seated_speaker_turns_head` |
| 19.21 | When `ANIMATION_STRIKE` displaces `BONE_WEAPON` far from `R Hand` (`name == 14`), `people_hold` keeps the drawn weapon anchored at its bind grip offset in `R Hand` | TESTED. Test: `held_weapon_stays_in_the_hand_during_strike` |
| 19.22 | Of gloves one sits on the bone of each hand of whoever fights with them, in every movement; the pair as it lies on the ground is in no hand | TESTED. Test: `gloves_sit_on_both_hands` |
| 19.25 | A ragdoll point moves only by `ball_room` and `ball_box` from a clear place, after stick lengths and hinges are solved, once per step, so it passes no wall, floor or closed door | TESTED (`ragdoll.rs`, 10,000 random-room falls). Test: `points_never_pass_walls_floors_or_closed_doors_in_random_rooms` |
| 19.26 | A ragdoll starts clear: sweep from the standing body's middle along the skeleton to each point (always sweeping `middle -> parent` with the child's own radius first); any blocked point starts where the ball stopped | TESTED (`ragdoll.rs`, incl. `people.cpp` radii & oversized child beside wall). Test: `blocked_death_pose_starts_clear_along_skeleton` |
| 19.27 | No ragdoll stick goes through anything solid at rest, and for at most three steps while falling | TESTED (`ragdoll.rs`, independent ray checks). Test: `sticks_do_not_penetrate_thin_posts_rails_and_edges` |
| 19.28 | At rest no point of a ragdoll's drawn skin is further than 6 units behind a wall or a floor (measured beside D1 across all rooms of the disc) | TESTED (`head_against_wall_stays_clear_of_wall`, `drawn_skin_clearance_across_all_disc_rooms` on `FNVPS2_FILES`: `total=21, seen=21, dropped=0, r_rest=9, r_fallback=12`, wall `7.75` (`1` vertex `v=268` on `ROOM04 0x1b8 spawn`, open in `docs/bugs.md`), floor `5.17`, vs D1 `53.29`). Test: `head_against_wall_stays_clear_of_wall`, `a_thigh_is_rolled_as_its_knee_bends` |
| 19.29 | A ragdoll settles for good in at most 8 s, with at least three points touching a solid, does not tremble before rest, and costs nothing after (or falls back to D1 via `!ragdoll_good(r)`: random `<= 5/100` overall & `<= 10/100` per room; real `$F` `660 <= 33`, `45 <= 3`) | TESTED (`ragdoll.rs` `100x100`: `334/10,000 = 3.34%`, max room `10/100`; `DIAG 660`: `25/660 = 3.79%`, `Q12 45`: `3/45 = 6.67%`, `bis=0`). Test: `settles_within_8s_without_trembling_and_stops_working`, `speeds_settle_calmly_and_level_floor_rests_within_4s`, `seated_pose_falls_with_head_under_60`, `points_never_pass_walls_floors_or_closed_doors_in_random_rooms` |
| 19.30 | At rest every ragdoll stick is within 5 % of its rest length, knees and elbows do not bend backward, hip flexion stays within 130 deg, spheres do not collapse, and the body is not upright | TESTED (`ragdoll.rs`, all 100/100 falls per room). Test: `rest_pose_keeps_stick_lengths_and_hinge_limits`, `hip_flexion_stays_under_130_degrees`, `settles_within_8s_without_trembling_and_stops_working` |
| 19.31 | Ragdolls are visual only: all 28 lists keep the same digests on and off in every picture, PC matches PCSX2, no state or game RNG is used, and shots hit dead actors where D1 places them (see 11.14) | TESTED (PC: 28/28 lists match picture by picture at `29.97/s` on `FNVPS2_FILES`; PCSX2 pending slot). Test: `ragdoll_activates_on_death_and_moves_drawn_pose_not_d1_bones` |
| 19.32 | Up to two ragdolls fall at a time (see 19.35; additional concurrent deaths use D1); up to eight resting poses are cached once (`4,480 B` packed `PackedJoint`); unloaded ground, loaded saves, pre-dead actors, unrecoverable stick crossings, invalid rest poses and drops > 128 below anchor use D1 (blending >= 0.5 s when seen); hips stay within 40 units horizontally of the story anchor; non-ragdoll hits and corpse shots never fill the push queue | TESTED (`corecheck/tests/ragdoll.rs`, `playcheck/tests/ragdoll.rs`). Test: `hips_stay_within_40_units`, `falling_off_floor_end_falls_back_to_d1`, `max_two_falling_and_third_uses_d1`, `fallbacks_for_pre_dead_loaded_save_and_unloaded_ground`, `fallback_blends_smoothly_when_seen_and_snaps_when_unseen`, `corpse_shots_do_not_starve_death_push_queue`, `non_ragdoll_hits_do_not_steal_death_push_slot`, `points_never_pass_walls_floors_or_closed_doors_in_random_rooms` |
| 19.33 | Everybody wears one closed skin, the player too: one piece with the arms and legs and one for what is worn on the head, no open edge, nothing in the air; what lay on the outermost surface is in its picture. Animals do not, nor do arms before the own eyes | TESTED on a made-up body; with the game `everybody_outdoors_wears_a_closed_skin`, which only runs when it is asked for. Not asked: hats and glasses, and that who gets no closed skin keeps the layers. Test: `layers_become_one_closed_skin_with_what_lies_on_it_painted` |
| 19.34 | Standing-pose strength decay (`RAGDOLL_STRENGTH_ON`, default ON; `RAGDOLL_B4_ON = true` selects B4 over B3) adds topple velocity linear in height (none opposing running), leg/foot hold until `>= 35°` lean or `0.50 s`, `5` one-sided minimum-distance sticks from `skeleton.nif` (`<= 6`), weak `0.5 s` lie-long pull once `chest < 40`, and rest height `<= 30` (except hips/shoulders); keeps laws 19.25–19.33 and all digests intact | TESTED. Test: `b3_strength_delays_fall_matches_target_and_keeps_laws`, `b4_topples_stretches_and_respects_skeleton_bounds`, `b3_strength_keeps_digests_and_settles_cleanly` |
| 19.35 | Up to two ragdolls fall at once (`RAGDOLL_SLOTS = 2`), each receiving `2` substeps per picture (`4` max/frame); a third concurrent death uses D1 immediately; two falling together settle on the exact same frames as each does alone | TESTED. Test: `max_two_falling_and_third_uses_d1`, `two_falling_together_rest_same_time_as_alone` |
| 19.36 | Whom a blast kills it throws up as well as over, by about a metre near its middle and hardly at its edge: higher than the game has it, for the eye. Laws 19.25 to 19.32 hold for them too, and who is alive or dead is the same | TESTED, 10,000 falls. Test: `who_is_thrown_up_by_a_blast_keeps_the_laws_of_falling` |
| 20.1 | A lock opens with its key or when it was picked, and with nothing else; then for good, on all its sides, also after a save | TESTED. Test: `a_lock_opens_with_its_key_or_by_work`, `some_locks_have_only_a_key` |
| 20.2 | It turns all the way only where it opens, and that is never closed to who has the skill | TESTED, 300 locks. Test: `a_lock_is_picked_or_not` |
| 20.3 | A pin goes only when one breaks, one for each break, and never below none | TESTED. Test: `a_lock_is_picked_or_not` |
| 20.4 | The page of a lock can be left at any time with one press, and nothing held from before does anything there | TESTED. Test: `a_lock_is_picked_or_not` |
| 20.5 | How a lock turns, stops and breaks pins is NVForever's | TESTED, 10,000 locks. Test: `ten_thousand_locks_are_as_nvforevers` |
| 20.6 | A terminal lets in who has the skill, and what an entry does it does with the terminal's own things | TESTED. Test: `a_terminal_does_what_it_says` |
| 20.7 | A locked hackable terminal (`lock > 0`, `< LOCK_CLASSES`, no key, not `OPEN`) opens `Page::HACK` only when `Science >= lock_needs(lock)` (leaving `Story::activate` and 20.6 untouched); unlocked and key-owned terminals bypass `Page::HACK` | TESTED. Test: `locked_terminals_require_science_and_bypass_rules` |
| 20.8 | `Page::HACK` gives 4 attempts with positional likeness (`0..len`), bracket pairs remove a dud or restore attempts without spending an attempt, and `CIRCLE` exits before lockout resetting attempts on re-entry without setting `HACK_LOCKED` | TESTED. Test: `hack_likeness_brackets_and_circle_reset` |
| 20.9 | 4 wrong guesses permanently set `HACK_LOCKED` (`0x8000`) and refuse future entry (showing `"Locked out"` with no CROSS prompt); guessing the password sets `OPEN`, awards `PICKED + lock_class(lock)` XP, opens the terminal immediately, and persists across save/load (`SAVE_VERSION = 10`, 0 new save bytes) | TESTED. Test: `hack_lockout_and_save_persistence` |
| 21.1 | What a perk does to a number of the rules is NVForever's, and it does it only with the weapons it is for | TESTED, 10,000 numbers, hits and shots. Test: `ten_thousand_numbers_are_changed_as_nvforevers`, `ten_thousand_hits_and_shots_are_as_nvforevers` |
| 21.2 | An aid heals as much as NVForever's, by the skill for it, and nothing that is only lent | TESTED, 10,000 aids. Test: `ten_thousand_aids_heal_as_nvforevers` |
| 21.3 | How fast one loads, draws and shoots follows agility and perks | TESTED. Test: `quick_hands_load_draw_and_shoot_faster` |
| 21.4 | A new level brings as many points as NVForever's | TESTED. Test: `a_level_brings_as_many_points_as_nvforevers` |
| 21.5 | Nothing is offered that nothing in the game uses, and a choice that changes nothing or only a part of what it promises says so | TESTED. Test: `a_choice_says_what_it_does_here`, `a_page_says_what_works`, `nobodys_skill_is_not_offered`, `a_perk_counts_for_whom_it_should`, `a_perk_makes_blows_come_faster`, `a_perk_for_what_is_thrown` |
| 21.6 | A trait that is more than numbers has the quest on the disc that does the rest | undone: only `#[ignore]` test `the_story_brings_what_it_needs` (needs the game) |
| 21.7 | Every second level brings a perk to choose; it waits until it is chosen, also in a save, and none is lost | TESTED. Test: `every_second_level_brings_a_choice`, `a_perk_of_a_new_level_is_chosen`, `an_attribute_grows_by_one` |
| 21.8 | Offered is what NVForever offers to the same player at the same level | undone: only `#[ignore]` test `offered_is_what_nvforever_offers` (needs the game) |
| 21.9 | A perk that is meant against somebody counts against nobody else, and of its ranks only the highest counts | TESTED with the game, 20,000 numbers. Test: `a_rank_takes_the_place_of_the_one_before`, `a_perk_against_one_kind_of_creature` |
| 21.10 | A perk that is a stage of a quest sets that stage once, when it is chosen | TESTED. Test: `a_perk_sets_its_stage_once` |
| 21.11 | Who goes through the pages at the town's edge and changes nothing is who they were | undone: only `#[ignore]` test `the_revision_keeps_what_there_is` (needs the game); `tools/revision.errands` walks manually |
| 21.12 | What is eaten, drunk and injected gives, takes and lends what it does in NVForever: at once, second by second, or for a while | TESTED, 10,000 aids. Test: `an_aid_gives_at_once_by_the_second_or_for_a_while`, `ten_thousand_aids_work_as_nvforevers` |
| 21.13 | Its time is the time of play: it stands still under pages, in talks and while the disc is read | TESTED. Test: `time_is_the_time_of_play` |
| 21.14 | The same thing taken again works longer and not stronger; different things add up | TESTED, 10,000 aids. Test: `the_same_again_works_longer_not_stronger`, `ten_thousand_aids_work_as_nvforevers` |
| 21.15 | What was lent is gone after its time to the last bit, whatever happened in between, and is never taken for one's own | TESTED, 1,000 orders. Test: `a_thousand_orders_leave_nothing_behind`, `what_is_lent_is_not_ones_own` |
| 21.16 | No more is taken from an attribute or a skill than there is, and no more is given back; nobody dies when lent health goes back | TESTED. Test: `no_more_is_taken_and_given_back_than_there_is` |
| 21.17 | What works is saved and goes on from there; what finds no room is neither taken nor lost | TESTED, a save at every third step. Test: `what_works_goes_on_from_a_save`, `what_finds_no_room_is_not_taken`, `what_works_goes_on_from_the_card` |
| 21.18 | A page says what taking a thing now would do, and for how long; the page of who one is says what works and how long still | TESTED. Test: `a_page_is_told_what_an_aid_would_do_now`, `ten_thousand_aids_work_as_nvforevers`, `the_pages_say_what_works_and_for_how_long` |
| 21.19 | Who takes a thing that one can come to need comes to need it as likely as in NVForever; what is missing then is missing only while nothing of such a thing works, until it is cured, and nothing is left of it | TESTED, 10,000 aids. Test: `ten_thousand_aids_work_as_nvforevers`, `who_takes_much_comes_to_need_it`, `what_is_missing_waits_until_nothing_works` |
| 21.20 | What a task needs stays with the player: it is not put down, put into a chest or sold, neither one nor all, and each time one sentence says so. It weighs nothing. Only a script or a recipe of the game itself takes it | TESTED, also every such thing of the player's disc. Test: `what_a_task_needs_stays`, `what_a_task_needs_stays_on_the_disc` |
| 21.21 | Who carries more than they can walks, as in NVForever: no faster than 86.8 units a second, at any rate of pictures, and what is over by less than one is not over. It is said once when it begins, and in the book. Nobody else goes otherwise than before | TESTED. Test: `who_carries_too_much_walks`, `the_book_says_what_is_too_much` |
| 21.22 | Who falls deeper than 600 loses what NVForever takes for it, the player and people, and no armour helps. It counts from the highest point in the air to where they stand, at any rate of pictures. Who is put somewhere, comes to a place, or goes on from a save loses nothing by the way down from there | TESTED. Test: `a_fall_is_as_deep_as_from_its_highest_point`, `a_fall_costs_what_it_does_in_the_game`, `who_falls_deep_is_hurt` |
| 21.23 | A hit on a part of somebody takes from its condition, 100 when whole: what it took from the health without the part's own factor, times what the weapon does to limbs, against the share of all health that the part can lose; of the player half of it. Never below 0, where it is broken, once | TESTED, for each bone. Test: `a_hit_takes_from_the_part_that_it_meets`, `a_line_finds_the_part`, `where_the_player_is_hit_says_what_is_hurt`, `whoever_cuts_off_is_told_of_each_hit` |
| 21.24 | Broken: the head notices less (4 of perception) and aims worse; an arm aims worse and strikes weaker, and who is not the player drops the weapon at that hit; a leg makes slower, both more; the trunk makes every hit stagger, once in three seconds. The player's own sight wavers, and one line says which limb it is and what that does | TESTED. Test: `a_broken_limb_does_what_it_does`, `who_has_broken_legs_is_slower`, `a_broken_arm_lets_the_weapon_go`, `a_broken_trunk_makes_every_hit_stagger` |
| 21.25 | A blast takes a thirtieth of its harm from the trunk and 0.16 and 0.08 of it from the legs; a fall half of its harm from one leg, in points | TESTED. Test: `blasts_and_falls_go_into_the_legs`, `a_burst_and_a_deep_fall_hurt_legs` |
| 21.26 | Which part of the player is hit follows from the height and the side of the hit | TESTED. Test: `where_the_player_is_hit_says_what_is_hurt` |
| 21.27 | Medicine that is good for limbs gives each a sixth of what it heals; used on one limb, in the book, that one gets all of it. The doctor's bag and the town's doctor make all of them whole. Nothing goes above 100 | TESTED, the bag and the 65 aids of the opening against NVForever. Test: `the_page_of_the_limbs_heals`, `a_script_that_mends_all_limbs_is_a_dose` |
| 21.28 | Each limb's condition is in the save and is seen: the player's in the book, an enemy's in the table of aimed fire. Limbs take at most 96 of the 128 places for changed values, so a script always finds one | TESTED. Test: `limbs_are_kept`, `a_full_table_leaves_room_for_scripts`, `the_page_of_aimed_fire_holds_whatever_comes` |
| 21.29 | Without the table for aimed fire no limb takes harm; a list of errands in which none is hit plays as before | TESTED, and by the 30 lists. Test: `without_the_table_nothing_breaks`, `who_never_presses_it_plays_the_same_game` |
| 21.30 | Nobody alive loses a body part except by the killing hit; a corpse hit uses the same odds counted as crippled; a part already gone is never rolled again | TESTED. Test: `alive_actor_never_loses_part_and_corpse_never_rerolls_gone_part`, `ten_thousand_kills_match_nvforever_dismember` |
| 21.31 | Dismemberment odds and cut-vs-burst split match NVForever's `fnv_combat::dismember::chances/decide` (10,000 rolls, one roll per hit, overkill ignored, `sole_abs_torso`, Bloody Mess, `OnHit::Neither`) | TESTED, 10,000 rolls. Test: `ten_thousand_kills_match_nvforever_dismember`, `sole_abs_torso_and_bloody_mess_edge_cases` |
| 21.32 | Losing a part removes all severable/explodable parts sharing its actor value (only explodable ones burst); torso explosion marks `{0,1,3,5,7,10}` gone and leaves `{2,4,6,8,9,11..14}` returning `0`, hiding the body while keeping collision and looting | TESTED. Not asked: which parts share a value of the actor, nor that an exploded body still collides and can be looted. Test: `torso_explosion_marks_exact_six_locations_and_leaves_others_zero`, `chain_filters_parts_and_caps` |
| 21.33 | One actor model holds parts and caps via `ActorBatch::zero` (`part <= 6`, `bit 3` torso cap, `bit 4` piece cap, `bits 5..=31 == 0`); `BP_TORSOSECTION_X` stays `part = 0`; hats/glasses/hair follow `HEAD`; `actor_check` rejects invalid bits | TESTED. Not asked: that hats, glasses and hair go with the head. Test: `actor_check_rejects_invalid_batch_zero_bits`, `batches_sort_by_part_keep_stump_and_separate_caps`, `simplify_and_weld_preserve_part_tags_and_stump_boundary` |
| 21.34 | A part that is cut off lies or flies by itself, one at a time. It is drawn whole, with the end that closes it, and as bright as the one it came from. Its corners go where its owner would have them, who leaves these batches out | TESTED, 40 random people: owner and piece together are as if each were alone. Test: `a_piece_that_flies_is_whole`, `a_piece_is_as_bright_as_its_owner`, `a_piece_and_its_owner_are_as_if_each_were_alone`, `sever_piece_head_and_limb_settle_without_three_contacts_or_40u_tether`, `chain_filters_parts_and_caps`, `sever_show_aligns_detached_head_and_limb_with_piece_pos`, `a_piece_goes_when_its_owner_rises`, `chains_fit` |
| 21.35 | Gone parts clear `AimEnemy::skin`, drop held weapon on `L_ARM`/`R_ARM` (skipped if transferred on death), and update `PersonNow::zero[0..1]` synchronously before `OnDeath`; `IsLimbGone a [b]` (`a > b` returns `0`) and `GetKillingBlowLimb` (`-1..14`) report them | TESTED. Test: `on_death_sees_gone_head_and_killing_blow_limb_synchronously`, `arm_loss_drops_weapon_unless_transferred_and_head_loss_keeps_body_armour`, `aim_enemy_skin_mask_clears_gone_parts_and_the_save_keeps_it`, `lethal_strike_severs_before_on_death`, `sever_hit_materializes_has_own_and_unequips_unowned_npc_gear` |
| 21.36 | Gone parts and killing blow limb persist in `PersonNow::zero[0..1]` (no new bytes in `story::State`, `zero[1]` `bits 0..=3` = `0` for `-1`/old save or `1..=15` for `loc 0..=14`, `bits 4..=7` = 4 reserved bits) | TESTED. Test: `killing_blow_limb_and_old_save_zero_decode_cleanly`, `aim_enemy_skin_mask_clears_gone_parts_and_the_save_keeps_it` |
| 21.37 | All `tools/*.errands` lists whose fights sever nobody keep their exact digests | MEASURED. Not asked: the comparison itself, made once when it was built; since then a release asks whether the lists end as the last time. Test: `tools/ends.py` |
| 21.38 | `Story::shot_costs(weapon, rounds)` applies the player's `POINT_ITEM_DMG` (`68`) odds (clamped `>= 0`) to weapon wear for shots and blows; armour wear is unchanged | TESTED. Test: `perk_changes_weapon_wear` |
| 21.39 | On player weapon hits and blasts, `Odds::cut` reads `POINT_THRESHOLD_ATK` (`58`) and subtracts positive values from the target's DT, floored at `0` | TESTED. Test: `attacker_dt_perk_subtracts_threshold_to_zero` |
| 21.40 | When the player holds `POINT_LIGHT_ITEM` (`55`), `Story::carried(player)` halves per-unit weights `<= 2.0` while `weight_of()` display, prices, and non-player containers stay unchanged | TESTED. Test: `light_items_perk_halves_light_weight_in_carried` |
| 21.41 | When the player holds `POINT_SEE_HEALTH` (`47`), `Hud` populates `hit_anatomy`, `hit_hp`, and `hit_dt`, and `draw_hit` prints `"HP:<h> DT:<dt>"` below the hit bar clear of hint 3 and passing subtitles | TESTED. Test: `see_enemy_health_draws_hp_and_dt_under_bar` |
| 21.42 | `use_here(const Story &, Form)` states plainly (`<= 80` chars, ending in `.`) what does not work in 0.1.0 for radiation (`pt=44`), skill books (`pt=11`), spent casings (`pt=57`), and perks `00165180`, `00031DE3`, `00031DAA` | TESTED. Test: `unsupported_perk_pages_state_honestly` |
| 21.43 | What was cut off lies there until the player leaves the room or is taken back after dying: in that moment whoever lost it is whole | TESTED. Test: `what_was_cut_off_is_gone_when_the_player_comes_back` |
| 22.1 | A call that names something of the wrong kind, nothing, or what is not on this disc changes nothing and answers 0 | TESTED. Test: `what_is_of_the_wrong_kind_changes_nothing` |
| 22.2 | Whatever the arguments, a script call ends | TESTED. Test: `a_list_that_holds_itself_has_an_end`, `nothing_but_nonsense` |
| 22.3 | A number is held to 32 bits, what is no number is 0, and -0 is 0 before it gets anywhere | TESTED. Test: `numbers_at_the_borders` |
| 22.4 | Called rightly, a function does what NVForever's does, and statements answer 0 | TESTED. Test: `every_function_does_what_it_should`, `what_does_nothing_does_nothing` |
| 22.5 | A program ends as in NVForever's interpreter within single-precision 32-bit limits | TESTED. Test: `programs_by_chance_end_as_nvforevers` |
| 23.1 | Who never presses L2 plays the same game to the last bit of the story's state, with the table for aimed fire and without, as long as no limb takes harm (21.23 is of every fight) | TESTED in Kilnlight with limbs that take none. Test: `who_never_presses_it_plays_the_same_game` |
| 23.2 | Every roll of an aimed shot is made at the number that was shown when it was queued; as many hit as the numbers say | TESTED, 4,100 shots. Test: `shots_hit_as_often_as_was_shown_and_whom_was_meant`, `a_blow_runs_up_to_them` |
| 23.3 | Chance, cost, queue, bursts, points coming back and critical hits of aimed fire are NVForever's | TESTED, 10,000 shots, 1,000 queues. Test: `ten_thousand_aimed_shots_are_as_nvforevers`, `a_thousand_queues_are_as_nvforevers`, `points_are_asked_again_when_a_shot_begins` |
| 23.4 | Never more points or rounds are spent than were there, and none for a shot that did not leave. A burst is paid with its first round; what of it cannot leave after that is lost | TESTED. Test: `shots_hit_as_often_as_was_shown_and_whom_was_meant`, `a_thousand_queues_are_as_nvforevers`, `a_throw_drawn_back_waits_for_a_new_press` |
| 23.5 | While one looks and chooses not one byte of the story's state changes, and CROSS without a shot and START do nothing | TESTED. Test: `nothing_changes_while_one_chooses`, `start_ends_it_and_pauses` |
| 23.6 | From every state, whatever is pressed or happens, aimed fire is over within a time that can be counted: drawing after 2 s, looking after 11 pictures, playing after a minute and a half at the very most (16 shots that each wait 1 s of the slow world for the weapon; without such trouble one second for each shot and two at the end). Another weapon, a page, a talk, a seat or death end it in the next picture. Then speed, view and controls are as before | TESTED. Test: `whatever_happens_ends_it_at_once`, `it_is_over_in_time_whatever_is_pressed` |
| 23.7 | An aimed shot never goes through a wall, a closed door or somebody else, and a part that is hidden, or beyond the land that is loaded, shows 0 | TESTED. Not asked: the closed door and the edge of the loaded land. Test: `a_hidden_part_shows_nothing` |
| 23.8 | An aimed hit strikes the one and the part that were chosen; a miss never strikes that one | TESTED. Test: `shots_hit_as_often_as_was_shown_and_whom_was_meant`, `a_miss_never_strikes_whom_it_was_meant_for` |
| 23.9 | The same buttons give the same fight, from the eyes and from behind | TESTED. Test: `from_behind_it_is_the_same_fight` |
| 23.10 | A damaged table for aimed fire is refused with a reason, and never read beyond its end | TESTED, 200,000 damaged tables. Test: `a_damaged_table_is_refused_or_harmless` |
| 23.11 | Who is no enemy is never in the list, and no aimed shot hurts them: a miss goes another way, and a pellet that would meet them does nothing | TESTED. Test: `a_friend_is_never_hit`, `who_makes_peace_is_not_struck` |
| 23.12 | While one chooses, the chosen part of the chosen one shines and all else of them is dark; at every other time everybody is lit alike | TESTED. Test: `the_chosen_part_shines_and_no_other`, `a_part_that_is_picked_out_shines` |
| 23.13 | A queued shot waits while somebody hides from it, all shots of a queue together one second of the slow world; then it is left out, costs nothing, and one line says so. What R1 cannot do on the page is not said, the word is grey | TESTED; MEASURED with the 30 lists. Test: `a_shot_waits_for_who_is_hidden_and_says_so`, `nothing_is_said_of_a_press_that_was_grey` |
| 23.14 | With blades, clubs and fists those can be chosen who are within twice the reach, 300 units at most. The player runs up to them by the ordinary walking; a queued blow is struck only from as near as by hand. A second of the slow world on the way, and it is left out: unpaid, and told | TESTED. Test: `a_blow_does_not_run_over_an_edge`, `a_blow_runs_up_to_them`, `a_blow_over_a_rail_is_left_out` |
| 23.15 | Each queued throw takes one from the belongings when it leaves, and no more can be queued than are there. It flies in the lower of the two arcs that come down at the part, and hits or bursts as one by hand; so does what a launcher sends. A miss comes down beside it | TESTED. Not asked: that it is the lower of the two arcs. Test: `what_is_thrown_leaves_the_hand_and_is_waited_for`, `a_spear_hits_as_often_as_was_shown` |
| 23.16 | When the last throw has left, the view stays until all that the player sent has gone off, for three seconds of the slow world at most; then it is shown as a last hit is (23.22) | TESTED. Test: `what_is_thrown_leaves_the_hand_and_is_waited_for` |
| 23.17 | A special blow is there for who has the skill that it asks for. It costs its own points instead of the usual ones, multiplies the damage, and makes them stagger if it has an effect in the game | TESTED. Test: `a_special_blow_costs_and_does_its_own`, `a_special_blow_that_is_refused_is_heard` |
| 23.18 | Only who is an enemy can be chosen, whatever the weapon; mines cannot be aimed. A blast asks nobody, as by hand | TESTED. Test: `a_friend_is_never_hit`, `a_launcher_is_aimed_and_a_mine_is_not` |
| 23.19 | While one chooses, the camera moves from the player's head toward the chosen target until it fills about 0.6 of the picture height (for near, mid, and far targets), clamped before any wall, closed door, or ground and never nearer than 40 units to the target. It never goes where the loaded land does not hold what is seen from there. What is missing the lens does, up to five times as near | TESTED. Test: `vats_camera_frames_target_and_clamps_to_walls`, `the_page_looks_only_from_where_the_land_holds` |
| 23.20 | While one chooses, the scene behind the page is slightly darkened, the chosen target's unchosen body is dimmed instead of brightened, and the chosen part is overlaid in pulsing interface colour (`STYLE_ACCENT`) | TESTED. Test: `vats_highlight_dims_scene_and_pulses_chosen_part` |
| 23.21 | Opening, choosing, queueing, refusing, going, and leaving aimed fire emit dedicated `Cue::VATS` cues in existing `SOUNDS.DAT` (`Where::Everywhere`, zero new disc root files) without generic menu clicks | TESTED. Test: `vats_events_emit_dedicated_cues`, `vats_cues_pack_into_everywhere_bank` |
| 23.22 | While the shots leave the world goes at 0.5, and each leaves within a second. A hit in the middle is then shown for 0.5 s at 0.25, the last one and one that kills for 1.8 s at 0.2; a throw when it has gone off. Meanwhile nothing leaves, nothing is paid, and what hits the player takes nothing. CIRCLE ends what is shown, and nothing else | TESTED. Test: `a_hit_is_held_and_the_last_one_for_longer`, `what_is_thrown_is_held_when_it_goes_off`, `what_is_shown_costs_the_player_nothing` |
| 23.23 | A hit is shown from beside them only from a place inside the loaded square, from which it is known what is seen, with a free line to where they were hit, 40 units free to both sides and behind, and nobody within 40 units. If there is none, it is shown from the player's eyes with the lens. Indoors the same rule decides, there is no other | TESTED. Test: `no_picture_is_seen_from_where_the_last_one_was`, `a_hit_is_seen_from_where_there_is_room` |
| 23.24 | In the picture of a hit they fill 0.6 of its height, for the last one 0.7; less only if they are nearer than 70 units or the lens ends (five times). Who falls, and what was cut off, stays in the picture | TESTED. Test: `a_hit_is_seen_from_where_there_is_room`, `the_hit_camera_follows_a_late_fall_without_a_jerk`, `a_standing_target_keeps_their_head_in_the_hit_camera` |
| 23.25 | How the shots are shown is only drawing: with the table's `view` 0 or 1, from the eyes or from behind, the same buttons give the same fight | TESTED. Test: `the_camera_of_the_shots_changes_nothing`, `from_behind_it_is_the_same_fight` |
| 23.26 | While the shots leave there is nothing over the picture but the name, health bar, and known HP/DT of who is shot at (tag boxes stay hidden), and the red edge when the player is hurt. Notes wait | TESTED. Test: `nothing_is_written_over_the_shots` |
| 24.1 | Hit direction shows on the red edge of `draw_hud`, strongest on the side the blow came from | TESTED. Test: `hurt_edge_follows_the_direction_of_the_blow` |
| 24.2 | With a weapon drawn, a living enemy under the cross with a free line (1 ray per 0.1 s, at once on target change; display-only, zero `Battle::rays`/digest impact) shows name and health bar at `LABEL` immediately; priority is VATS target, lock, enemy under cross, then last hit (3 s alive, 1 s empty dead unless replaced by another enemy under cross); `CROSS` prompts win | TESTED. Test: `hit_bar_yields_to_cross_prompt_and_empties_when_dead`, `hit_target_only_tracks_player_hits_and_times_out`, `enemy_under_cross_bar_priority_throttle_and_lock_switch` |
| 24.3 | Broken limb (`<Limb> broken`, or all limbs broken by a blast in one line such as `Body, left leg, right leg broken`, on `HURT`), `Critical` and/or `Sneak` (on `CLAY`) show dark `STYLE_ON` letters in centered filled box(es) under the bar (limb first when both) for 1.5 s (a new broken limb replaces the old one at once with its whole 1.5 s), fading in the last 0.3 s, never through `MENU_NOTES`; name, bar, and HP/DT never jump; Hint 3 yields; tags never move to another name | TESTED. Test: `limb_one_replaces_with_full_timer_and_blast_lists_all`, `blast_limbs_fit_in_one_box_under_bar`, `hit_tags_show_boxes_under_bar_named_limb_fade_and_yield`, `enemy_under_cross_bar_priority_throttle_and_lock_switch` |
| 24.4 | Pad vibration responds to firing, hits and blasts, defaults on, and persists in the save | TESTED. Not asked: that a shot, a hit and a blast of the game start it: the test calls it itself. Test: `shake_responds_to_events_and_respects_option`, `shake_option_persists_across_saves` |
| 24.5 | No motor runs on past 0.6 s or across pages, pause, disconnect, or loads | TESTED. Not asked: the controller that is pulled out. Test: `shake_stops_after_timeout_pages_and_load`, `no_motor_runs_on` |
| 24.6 | Hold-L1 target lock follows `proofs/tla/LockOn.tla`, hands the target to VATS, and defaults on while list digests run with `free` | TESTED. Not asked: that the lists run with `free`. Test: `lock_law_fuzz_and_mutants`, `lock_hands_target_to_vats_and_requires_new_press`, `lock_option_persists_across_saves`, `lock_hud_draws_brackets_and_yields_to_cross`, `proofs/tla/LockOn.tla` |
| 24.7 | Five difficulty levels scale player dealt and borne harm once, leave others and XP unchanged, report through `GetGameDifficulty`, and persist in saves | TESTED. Test: `each_harm_is_multiplied_once`, `a_fall_is_borne_by_the_level`, `the_level_is_chosen_in_the_options_and_kept`, `death_does_not_change_the_level`, `every_function_does_what_it_should` |
| 24.8 | At the usual difficulty level every list keeps its digest picture by picture | MEASURED. Not asked: the comparison itself, made once when it was built; since then a release asks whether the lists end as the last time. Test: `tools/ends.py` |
| 24.9 | Control hints, four in a fight and two for waiting and sleeping, run from one table, learn and yield to higher HUD items, and persist in saves | TESTED. Test: `fight_hints_table_randomized_rules`, `fight_hint_draw_weapon_shows_after_2s_and_learns`, `the_key_to_wait_is_told`, `hints_option_and_learned_persist_across_saves`, `fight_hint_renders_at_label_and_yields_to_bar_cross_reload_notes` |
| 24.10 | While crouching with hints on, the HUD shows Hidden, Detected, Caution or Danger from existing sight and combat state with zero extra rays | TESTED. Test: `hidden_states_follow_nvforever_priority_and_exclusions`, `hidden_sign_updates_from_minds_and_options`, `sneak_sign_renders_four_states_and_yields_to_hints_pages_away_quiet` |
| 24.11 | Completing either town-fight quest without failing opens one plain ending page once per game after 20 s of calm | TESTED. Not asked: the quest of the other side, only the one of the town's. Test: `ending_page_opens_once_after_20s_calm_and_persists`, `a_hurried_press_does_nothing_to_the_page_that_comes` |
| 24.12 | Opening film headers, v3 word sums, IPU skip bits, audio-led timing, stereo ring uploads and drain state machine (`proofs/tla/Film.tla`) reject corrupt data and drain safely | TESTED. Test: `valid_header_and_chunks_pass_and_corruption_is_refused`, `fifo_playback_read_error_and_corrupt_chunks_drain_cleanly`, `audio_lead_clock_drops_frames_more_than_50ms_late`, `timing_waits_ahead_and_caps_at_100ms`, `audio_channels_start_together_and_end_without_restart`, `audio_uploads_stay_within_ring_and_hit_wrap_exact`, `idec_skip_bits_matches_mpeg2_slice_reader`, `broken_films_are_refused_and_drain_cleanly`, `word_sum_matches_and_es_buf_compacts_only_when_needed`, `reads_drain_waits_for_in_flight_piece_before_freeing_memory`, `film_leave_drains_from_any_playing_state`, `proofs/tla/Film.tla` |
| 24.13 | Every new game plays the opening film when present without `ERRANDS.DAT`; first press shows skip hint for 3 s, second `CROSS` or `START` skips and drains | TESTED. Not asked: that every new game plays it, nor what `ERRANDS.DAT` does, only the two presses. Test: `two_press_skip_follows_law_24_13` |
| 24.14 | Pure-Rust intra-only MPEG-2 and stereo ADPCM encoding is deterministic and matches its cosine basis and downscaling checks | TESTED. Test: `encodes_deterministic_intra_stream_with_sequence_headers`, `dct_table_literals_match_cosine_basis`, `downscales_2x_and_general_planes_deterministically`, `lp_taps_sum_is_unit_gain`, `streaming_matches_single_shot_and_keeps_snr` |
| 24.15 | After the opening film ends, `region` returns to the exact byte size it held before (verified across 10 PCSX2 plays) | undone: EE-only `region_release`/`region_start` in `runtime/ee/game.cpp`; measured in PCSX2 only (no automated PC test) |
| 24.16 | Left and right bring only weapons (up to five) that the player gave a place in the bag: no weapon has two, nobody else changes one, right and then left is the same again, every one that can be used is reached, and what is gone or broken is passed over and keeps its place | CHECKED (`proofs/tla/Quick.tla`), TESTED. Test: `the_places_go_as_in_the_model`, `left_and_right_bring_what_was_chosen`, `the_bag_gives_and_shows_the_places` |
| 24.17 | Up takes the one thing that the player chose and never another; what heals is not taken by somebody well, nor the last of what a recipe without a skill takes; its sign is shown when it would help | TESTED. Test: `up_takes_what_was_chosen_and_nothing_else`, `up_keeps_what_mends_limbs_for_a_limb`, `up_says_why_it_takes_nothing`, `quick_heal_does_nothing_at_full_health`, `quick_keys_are_shown_when_they_help`, `the_bag_gives_and_shows_the_places` |
| 24.18 | What was chosen is saved, stays when one dies, begins empty with a new game and with a save from before | TESTED. Test: `what_was_chosen_is_saved_and_outlives_a_death`, `what_cannot_be_is_not_taken_from_a_save` |
| 24.19 | What was refused in the bag is said until the next press, and not beside another thing nor after a place was freed. Only TRIANGLE leaves it: after a refused SQUARE it means "all of them", and the answer is the same | TESTED. Test: `a_refusal_in_the_bag_ends_with_the_next_press` |
| 24.20 | The first time the bag is open on a weapon or on a thing to take, the line under it says what R2 is for (nothing under anything else); once one of that kind is chosen or the bag is closed and opened again after seeing it, the line returns to carry weight; each kind is told on its own, and only the bag gives places | TESTED. Test: `the_bag_says_once_what_the_key_is_for`, `each_kind_in_the_bag_is_told_once_on_its_own`, `only_the_bag_gives_places` |
| 25.1 | The loading page changes nothing: all 30 lists give the same digests as before, and saved games stay readable | MEASURED (PC 30 of 30; PCSX2 `opening` `0x32297755`, 0 late). Not asked: the comparison itself, made once when it was built; since then a release asks whether the lists end as the last time. Test: `tools/ends.py` |
| 25.2 | Order: page ready, reading, page finished, textures of the new place, first picture. No texture is written while a picture that uses its memory is under way | TESTED. Test: `law_25_2_order_is_page_ready_read_wait_textures_first_frame` |
| 25.3 | Every block that a head names lies within the file, on a sector's edge; a bad file gives today's way (kept and fuzzed like the other formats) | TESTED. Test: `law_25_3_cpp_validator_accepts_good_and_rejects_bad_or_fuzzed`, `bad_and_truncated_files_are_refused` |
| 25.4 | A tip fits in its band with our font at 640 wide, for all records that are on the disc; one that does not fit is left out and counted | TESTED. Test: `overlong_and_unencodable_tips_are_excluded_and_counted`, `tip_band_keeps_safe_margin_around_text_and_screen_edges` |
| 25.5 | Each place on the disc has at least one page; the same one never comes twice in a row | TESTED. Test: `law_25_5_cpp_selector_matches_rust_and_never_repeats`, `selector_alternates_never_repeats_and_covers_all_places` |
| 26.1 | Of the player's things, each shot takes its part of the weapon's health, whether it hits or not; a blow only when it lands; bare hands and what is thrown are not worn. The rounds change how much. A hit takes from what covers that part, by what it stopped | TESTED (NVForever's sums, 10,000). Test: `so_many_shots_are_in_a_gun`, `bare_hands_never_break`, `a_blow_wears_only_when_it_lands`, `a_hit_wears_what_it_hits`, `ten_thousand_things_wear_as_nvforevers` |
| 26.2 | A weapon below three quarters does less; clothes below half stop less, never less than 60 % of what a new one does. Above that nothing is different from a new one | TESTED (NVForever's sums, 10,000). Test: `ten_thousand_things_wear_as_nvforevers`, `ten_thousand_hits_and_shots_are_as_nvforevers`, `a_worn_weapon_does_less` |
| 26.3 | At nothing a weapon leaves the hand and cannot be taken again. Another one of its kind mends it and is used up; one line says when it does less and when it is broken | TESTED. Test: `what_is_broken_leaves_the_hand_until_it_is_mended`, `so_many_shots_are_in_a_gun`, `a_worn_weapon_is_mended_in_the_bag` |
| 26.4 | Of each kind that somebody has one is the used one: it leaves last and keeps its condition with whoever gets it, in a chest and in a save. Nothing makes it better but mending | TESTED. Test: `the_used_one_leaves_last_and_stays_as_it_is`, `what_a_task_needs_is_not_used_up_for_mending` |
| 26.5 | 30 things can be worn at once: one at each of the twenty places of the body (16.7), a weapon and nine others. If one more is, it takes the place of the one of them nearest to new, which is as new again, also when the new one is nearer still; never of the worst | TESTED. Test: `the_nearest_to_new_is_forgotten` |
| 26.6 | A weapon that breaks while aimed shots leave ends it: what is queued behind is not paid | TESTED. Test: `a_gun_breaks_in_aimed_fire` |
| 26.7 | On a disc whose table of wear is empty the same game is played, bit for bit, as before there was wear | MEASURED. Not asked: the comparison itself, made once when it was built; since then a release asks whether the lists end as the last time. Test: `tools/ends.py` |
| 27.1 | What is put down leaves the bag and lies on the ground, as many as were put down; what is taken up leaves the ground. Nothing is there twice, and nothing goes but by 27.2 and 27.4. A save holds both together | TESTED + MODEL. Test: `nothing_is_lost_or_doubled` |
| 27.2 | Near the player it lies for as long as they like. Away from it for five hours of the story without a break, ten minutes at the clock's usual speed, it is gone when the next door is used; shorter ways do not add up | TESTED + MODEL. Test: `only_a_long_time_away_takes_it`, `it_waits_ten_minutes` |
| 27.3 | What a task needs is not put down (21.20), nor anything while the player is in the air or a script moves them | TESTED. Test: `what_may_be_put_down_and_how_it_comes_back` |
| 27.4 | Sixteen piles at most. For one more the oldest goes that does not lie near; if all do, the cheapest (the value of one times how many lie there), and of those the oldest, and that is said | TESTED + MODEL. Test: `nothing_is_lost_or_doubled`, `it_is_said_when_a_pile_near_by_goes`, `too_much_on_the_ground_is_said` |
| 27.5 | The used one goes down last and comes back as worn as it was; one kind within 60 units is one pile | TESTED. Test: `what_may_be_put_down_and_how_it_comes_back` |
| 27.6 | It is seen: a weapon as itself, what lies about in the same room too, everything else as a small bag. Under the cross it has its name, and CROSS takes the pile | TESTED. Test: `it_lies_there_until_it_is_taken_up` |
| 28.1 | The calendar loses nothing, by pictures of any length or by hours, on the first day and on the thousandth; whatever a script makes of the clock, the hour is one of the day | TESTED. Test: `the_calendar_loses_nothing`, `a_script_may_set_the_clock` |
| 28.2 | A midnight counts once, however long the step over it is | TESTED; the model. Test: `every_midnight_counts_however_long_the_step_is` |
| 28.3 | So many hours of rest do what so many hours of play do: goods, effects, the plans of all hours one after the other, what lies about elsewhere. More than in play: whoever goes by the clock does so in places that are not loaded, too | TESTED; the model. Test: `hours_of_rest_are_hours_of_play`, `the_clock_leads_people_elsewhere` |
| 28.4 | What counts seconds of play stands still in a rest and goes on from there: scripts, speech, what they wait for | TESTED; the model. Test: `what_counts_play_stands_still` |
| 28.5 | No rest while the player is held, talks, is in the air or fights, while something flies or somebody falls, with an enemy near (3,000 units outdoors, 2,000 indoors), or in the bed of others. Why is said; it is asked before every hour | TESTED. Test: `where_there_is_no_rest`, `a_body_stays_where_it_fell`, `nobody_sleeps_in_the_bed_of_others`, `an_enemy_ends_a_rest`, `who_is_taken_out_of_bed_sleeps_no_more`, `a_question_in_the_same_picture_goes_first`, `the_page_of_the_hours`, `the_hours_are_not_lost_with_a_life`, `the_page_of_sleeping_and_waiting` |
| 28.6 | An hour of sleep heals health and limbs; waiting heals nothing, nor does sleep the hard way (hardcore) | TESTED. Test: `sleep_heals_and_waiting_does_not` |
| 28.7 | A rest leaves nothing out and does nothing twice: a story comes to the same end, whoever was on the way arrives once and is where the plan of the hour leads, a round goes on where it was, who fell lies there, a seat has room for one | TESTED. Test: `whole_games_with_rests_come_to_their_end`, `people_are_where_their_hour_leads`, `the_hour_leads_through_a_door`, `a_script_may_lay_the_player_down`, `a_way_half_gone_is_not_begun_anew`, `a_round_goes_on_where_it_was`, `who_searches_gives_up`, `action_points_come_back`, `nobody_sits_down_on_the_player`, `a_fight_of_others_goes_on`, `who_goes_somewhere_unseen_is_at_its_door`, `who_lay_down_out_of_sight_gets_up_beside_the_bed` |
| 28.8 | A rest is in the save, and a save from before there was one goes on | TESTED. Test: `a_rest_is_saved_whole` |
| 30.1 | `LOADS.DAT` accepts v1 (`map_sector == 0`, `map_bytes == 0`) and v2 (sector-aligned `WMAP` v1 tail after prior blocks, `<= 24,576` B), and `wmap_check()` validates magic, version, CRC-32, finite bounds, power-of-two size, section bounds/alignment, marker table, and NUL-terminated names; bad or missing `WMAP` falls back without stopping | TESTED. Test: `law_30_1_loads_v1_and_v2_and_wmap_cpp_validator`, `wmap_roundtrip_and_attach_v2`, `wmap_rejects_bad_and_survives_fuzz` |
| 30.2 | Zero permanent RAM outdoors while closed; opening uses `<= 24,576` B in `region_top_take()` and compacts to `<= 5,120` B metadata after band-by-band VRAM upload past `room_address`; closing waits via `renderer_wait()` before releasing VRAM and `region_top_free()` | MODEL `proofs/tla/MapLoad.tla` (`MP-1` to `MP-6`); TESTED. Test: `map_lifecycle_respects_dma_and_zero_ram_when_closed` |
| 30.3 | `wmap_project()` maps world `(x, y)` monotonically into screen pixels (`+X` right, `+Y` up), clamps outside bounds, and rejects degenerate bounds; indoor player/target fall back to exterior door link; markers show discovered when `flags & 2` or within `4,096` units | TESTED. Test: `map_projection_zoom_doors_and_discovery`, `map_exterior_link_and_discovery_threshold` |
| 30.4 | Opening, zooming, or closing the Map tab adds zero bytes to saves and leaves story state, RNG, and `play_digest` unchanged; stories without an exterior world keep their existing tab count | TESTED. Test: `map_tab_preserves_digest_and_kilnlight_tabs` |
| 31.1 | Each drawn person or animal (not torso-burst, not in bed, not on bare mirror) casts at most one soft round shadow of two triangles from a procedural `32x32` `GS_PSM_8` radial alpha texture (`2.0 KiB` fixed VRAM, `0` converter changes) | TESTED. Test: `soft_shadows_stay_on_ground_and_bound`, `people_shadows_follow_ground_switch_and_digest` |
| 31.2 | Every shadow lies flat on the ground surface found beneath the actor (tilted to its normal, lifted `0.5 u`, no depth write); with no ground within `200 u` or unloaded land it is hidden so nothing floats in the air | TESTED. Test: `soft_shadows_stay_on_ground_and_bound`, `people_shadows_follow_ground_switch_and_digest` |
| 31.3 | Shadows are visual only (`shadows_off` switch, `0 B` in save, exact digests unchanged) and fit strictly inside `chain_words` (`<= 1` batch of `72` vertices + `1` texture switch) | TESTED. Test: `chains_fit`, `soft_shadows_stay_on_ground_and_bound`, `people_shadows_follow_ground_switch_and_digest` |
| 31.4 | All shadows together cost at most `0.1 ms` per picture on PCSX2 (otherwise disabled via `shadows_off`) | MEASURED in PCSX2. Test: `soft_shadows_stay_on_ground_and_bound` |
| 34.1 | At `15:30`, with the option off, or indoors (`0..10`), the DMA chain, clear colour, sky, and actor lighting are byte-for-byte identical to before | TESTED. Test: `dma_chain_is_identical_at_reference_and_fits_bounds_all_day`, `day_night_option_persists_in_save_header_byte_60`, `pause_options_row_toggles_day_night` |
| 34.2 | Outdoor tints vary continuously by `HOUR`, stay finite and bounded (`land <= 1.0`, `sky <= 1.99`, `actor <= 1.75`), and never push any vertex colour past `255` | TESTED. Test: `day_eval_is_neutral_at_reference_and_continuous_and_bounded` |
| 34.3 | An `HOUR` jump over `0.25` h triggers one dark fade that swaps at its peak and ends in finite time; turning off, going indoors, or loading never leaves the screen dark | TESTED + MODEL. Test: `day_fade_swaps_at_peak_and_never_sticks_dark`, `a_rest_outdoors_darkens_once`, `proofs/tla/DayFade.tla` |
| 34.4 | Optional lamp halos behind `STORY.DAT` light `night_only` lamps (`00171CDF`/`RGB < 0.02`) at night and hide them by day and at `15:30`; files without a tail run with `0` halos | undone: Commit 2 optional `LAMP` tail behind `STORY.DAT` deferred until coordinated `STORY.DAT` bump |
| 34.5 | All 30 lists keep identical digests, `ROOM11` stays `>= 2,560 KiB`, and both fights at `00:00` add `0` late frames | TESTED; MEASURED in PCSX2. Test: `day_night_option_persists_in_save_header_byte_60` |
| 35.1 | Switched off, indoors, or where a page hides the world altogether, every word sent to VIF, GIF and GS is what it was before there was any haze, but for the white of law 1.19; while the world is still seen through a page (talk, aim, box, trade, rest, pause, ending) haze stays as before the page opened | TESTED. Test: `haze_off_and_indoor_and_menu_send_the_same_words`, `haze_stays_on_wherever_the_world_is_seen_on_every_page`, `haze_switch_off_keeps_every_chain_word` |
| 35.2 | For every drawn corner the haze number is within 1 of 255 of `255*(far-w)/(far-near)`, stays in 0..255, never falls as distance grows, and is none nearer than the beginning (`haze_follows_the_straight_line_to_the_far_end`) | TESTED. Test: `tools/test_world_vsm.py` |
| 35.3 | Depth is the same to the last bit with and without haze for the same corner (XYZF2 24-bit Z at bits 68..91, ADC at bit 111, same numeric Z; `haze_keeps_every_depth_bit`) | TESTED. Test: `tools/test_world_vsm.py` |
| 35.4 | People, animals, what they hold, severed parts, things that lie about, doors, shadows, shots and smoke take the ground's haze; sky, horizon band, player's hands and weapon, and marks and letters (drawn outside `chain_build`) take none; added things fade to nothing | TESTED. Test: `haze_is_on_ground_things_and_not_on_sky_or_hands_or_added_colour` |
| 35.5 | The haze has the colour of the sky as it is drawn just above the land at that hour: the low sky of the disc (190, 179, 149, measured in pictures of PCSX2 at half past three) in the tint that the hour gives the sky, with the hour's glow over it. It is continuous with the hour and independent of the piece, and what the haze covers wholly is within 3 of 255 of the sky behind it at every quarter of an hour | TESTED. Test: `haze_colour_follows_the_hour_without_a_jump`, `a_far_thing_in_the_haze_is_as_bright_as_the_sky_behind_it` |
| 35.6 | Haze is at most a quarter at the largest distance from which anybody fires at the player: only who sees fires (`minds.cpp`), nobody sees farther than `notice_reach` (5,000 units outdoors with the game's settings), and no shot goes farther than the `range` of its weapon. It begins at half a cell (2,048 units, 28 m) and is whole at four (16,384, 228 m), a desert haze of our own. The weather that the original has over the town by day hides about as much at 70 m, a fifth, but only some 37 % at 228 m (worked out from the numbers in its file, not measured in a picture) | TESTED. Test: `haze_stays_under_a_quarter_where_fire_reaches`, `haze_stays_under_a_quarter_at_the_loaded_storys_farthest_fire` |
| 35.7 | A batch wholly nearer than the beginning takes today's loop with today's cycles; 14,000 hazed triangles cost at most 0.6 ms more in the model (`haze_costs_under_point_six_ms_and_fits_chains`); every haze chain fits the chain bound | TESTED. Test: `tools/test_world_vsm.py`, `haze_fits_the_chain_bound` |
| 36.1 | Switched off, every pose is what it is today, bit for bit; switched on, so is every pose of who is unarmed and on the ground, and every digest; and every decision of a fight is the same on and off, picture by picture at 30 and 60 per second, seed by seed | TESTED. Test: `gait_switch_keeps_unarmed_ground_and_digests`, `gait_switch_keeps_fight_decisions` |
| 36.2 | Who is armed and moves has the weapon within 2 units and 3 degrees of where AIM has it, seen from the feet and the view, but for the up and down of the hips | TESTED. Test: `armed_movement_keeps_aim_weapon` |
| 36.3 | A foot on the ground slides at most 15 % of its way, in walking and running to each of eight sides at three speeds, or no more than the forward walk itself does (each foot's own way; contact within 0.5 units; measured worst 27.6 % before, 12.8 % after; 0.35 speed forward 7.9 % before and after, worst side 24.2 % -> 10.7 %; 0.5 speed forward 9.5 % before and after, worst side 27.6 % -> 12.8 %; 0.75 speed forward 4.4 % before and after, worst side 22.1 % -> 7.7 %) | TESTED. Test: `feet_slide_no_more_than_forward_walk` |
| 36.4 | At 30 and at 60 pictures a second no bone turns more in one picture than it does at most in RUN, whatever is pressed: random ways, turns, drawing and putting away, jumps, by the ten thousand (largest turn between two moments of RUN 1.317/1.322 rad at 30/60; worst random turn 0.497/0.381 rad) | TESTED. Test: `no_bone_turns_more_than_in_run` |
| 36.5 | All points of the body stay in the box that hides who is not in view (`people_box`), or the box grows with them; severed parts and the thing in the hand stay where they belong | TESTED. Test: `gait_body_stays_in_box_and_parts_attached` |
| 36.6 | At most two movements more are sampled for a person, none for who is out of view, still or unarmed; nothing is allocated (heap in use unchanged over 200 armed moving steps/boxes); static memory grows by at most 512 bytes (measured +488 B for gait/#165/#169, +504 B with 45.1 `AimSheet`; out-of-view steps and jumps sample 0) | TESTED. Test: `gait_static_memory_and_samples_bounded` |
| 36.7 | Once a place is loaded, no step in it works out a pose for the air (`gait_air_bones == 0`), whether on the first jump or fall or when somebody with another body file appears later; the feet-apart moment is worked out once for every body file of the place while loading (including remembering files that have none) and stays exactly today's moment | TESTED. Test: `gait_air_moment_costs_at_most_two_bones` |
| 40.1 | The opening's words are found in the film's own sound only by a sure likeness: both mono at 8 kHz in 300–3400 Hz, own FFT, each place ≥ 0.6 and at least twice the next best more than 0.5 s away, all in order without overlap, otherwise no words and one note; under 20 s and 200 MB for a 290 s film | TESTED with made-up sound, including noise and tones under louder music and a 290 s sixteen-voice film under the time/memory budget. Test: `words_found_by_likeness_are_ordered_and_sure`, `noise_and_tones_as_voices_under_louder_music_are_found`, `missing_or_silent_voices_leave_no_words`, `two_alike_voices_are_refused_as_unsure`, `a_voice_out_of_order_is_refused`, `a_film_of_290_seconds_is_found_under_budget` |
| 40.2 | `opening.rs` reads `VIntroNarration`'s lines, text and voices through `gamedata`/NVForever as talks do; missing topic, voice, empty text or unreadable sound gives one note and no words; Windows-1252 misses become `?` as talks treat them | TESTED for line errors, one-voice rule, encoding and length limits; the real game's topic needs an install. Not asked: a real copy's topic here. Test: `narration_reports_missing_topic_lines_responses_text_and_voice`, `narration_needs_exactly_one_voice_file`, `narration_letters_match_talks_and_refuse_empty_or_long_lines`, `attach_opening_film_skips_for_errands_or_missing_file` |
| 40.3 | `FILM` v3 puts the words in their own sectors behind the header (`FWRD` count, times, 1–255 letter NUL-ended text, CRC-32; at most 64 lines), the header CRC covers the whole header sector with the CRC field zero, and the reader takes v3 only | TESTED. Test: `film_v3_writes_words_behind_head_with_checksum`, `words_limits_are_refused_before_a_container_is_made`, `valid_header_and_chunks_pass_and_corruption_is_refused` |
| 40.4 | `runtime/core/film.*` checks the words table before use (bounds, order, no overlap, text ends; a broken table means no words, never a broken film) and answers which words at a moment from the sound-lead clock; a sentence splits at spaces into parts of at most two lines of 560 dots sharing time by letters; fuzzed as the other files | TESTED. Test: `film_words_are_checked_timed_and_broken_at_spaces`, `film_words_header_and_table_checksums_and_lengths_must_agree`, `fuzz/words.cpp` |
| 40.5 | The option for subtitles is on from the start; `film_play` shows the words when it is on in the black band below the picture (at or above line 425, never on the picture) and the skip hint is in the band above the picture | TESTED for the default on; console-only drawing is not compiled on the PC. Test: `subtitles_start_on_and_can_be_turned_off` |
| 45.1 | In aimed fire, the sheet of a weapon that is thrown and bursts gives its own fuse and reach in metres ("goes off after 5 s, reaches 11 m"; without a fuse only the reach); when the player stands within that reach of the chosen enemy the line has the warning colour and says "you are in it"; it fits the page in every case; shots, harm and digests are unchanged | TESTED. Test: `a_burst_says_when_and_how_far_and_who_stands_in_it`, `aimed_sheet_says_fuse_and_reach_and_warns_in_blast`, `aimed_blast_line_fits_its_page`, `the_page_of_aimed_fire_holds_whatever_comes`, `who_never_presses_it_plays_the_same_game` |
| 45.2 | A mine in the hand with L2 does not open aimed fire and a line says why; if a mine already lies there, the line says where it lies and leaves it there; shots, harm and digests are unchanged | TESTED. Test: `mine_in_hand_says_why_and_where_an_old_one_lies`, `a_launcher_is_aimed_and_a_mine_is_not` |
| 47.1 | At the title, loading the room with `title_only` (without `models`, `things`, `head`, and `bodies`) leaves enough GS VRAM for both `SHEET_TITLE` (`512x256` + palette = `129 KiB`) and `SHEET_LOGO` (`256x64` + palette = `17 KiB`); `Menus::title_logo` draws `SHEET_LOGO` and its subtitle line independently of `Menus::titled` (`SHEET_TITLE`), and leaving the title performs a full load when no film or travel runs | TESTED. Test: `title_vram_fits_without_cast`, `title_logo_draws_independently_of_titled` |
| 47.2 | A picture shown on `SHEET_TITLE` from `TITLES.DAT` version 2 is always a complete `65`-sector entry (`1,024 B` RGBA palette + `131,072 B` `512x256` 8-bit pixels) whose sector-0 header (`0..=32` pictures, `title_count <= count`, non-overlapping sectors, zero padding, `0..=443` strictly rising unique `(place, picture)` entries) and CRC-32 both pass validation, or the title falls back cleanly to the room; the `132 KiB` transfer buffer is freed immediately after upload; choosing uses the console clock within `0..title_count` without repeating `last_shown` when `title_count > 1`, and always picks `0` when deterministic (bot/tests) | TESTED. Test: `title_pic_valid_and_rejected_corruption`, `title_pic_pick_rules` |
| 51.1 | On Title, highlighting `Continue` or `Load` looks up the newest good save's `place` (`SaveHeader::title.place`) in `TITLES.DAT` v2 and displays that ready-made picture; `ASK_LOAD` follows the save under the cursor; returning to `New game`/`Options`/`Back` restores the same random title view; an unmapped place keeps the existing title view; and pressing `Load` or `Continue` at any step of background card listing never drops the press | TESTED. Test: `title_save_place_selection_fallback_and_fade`, `title_press_during_listing_never_dropped` |
| 51.2 | Switching to a save's place picture on Title fades in over `1/3 s` (`10` frames at `30 fps`), mapping frames `1..10` monotonically to `alpha` in `1..0x80` (never `0`, which `menu_draw` treats as opaque) | TESTED. Test: `title_save_place_selection_fallback_and_fade` |
| 39.1 | A sentence that has a recording is over when its recording has been heard, and not before: while the console says that something of it is still to come, the story lets it be; the next sentence, the silence after it, the answers and the end of the talk wait for that. The same for what people say in passing. The mouth and the look at the speaker follow the same clock | MODEL `Line.tla` (L-1, L-3); TESTED. Test: `a_sentence_waits_for_its_recording`, `a_line_in_passing_waits_for_its_recording`, `the_game_hands_the_story_what_is_still_to_be_heard` |
| 39.2 | No disc holds anybody up: a sentence waits for its recording for at most 2 s and a picture after its own time. CROSS skips at once, and what comes after it in the line waits for its own recording as any sentence does. A speaker who is gone or dead is not waited for, and nobody waits once somebody else has the voice. Without a recording every sentence takes its own time as it did, to the picture: the errands' digests stay | MODEL `Line.tla` (L-2, L-4); TESTED, and the errands compared picture for picture. Test: `nobody_waits_past_two_seconds_for_a_disc`, `cross_skips_at_once_and_the_next_part_waits_too`, `who_is_dead_is_not_waited_for`, `another_speaker_takes_the_voice`, `a_number_without_a_recording_changes_nothing`, `a_skipped_sentence_costs_the_next_one_a_picture_as_before` |
| 39.3 | Before each picture the console tells how many seconds of the voice that was asked for last are still to be heard: the length of its recording less what was played; nothing when no voice runs or none was asked for; a thousand million while its length is not known yet or the sound goes round | TESTED. Test: `what_is_still_to_be_heard_is_told` |
| 39.4 | While the answers are shown, CIRCLE chooses the first answer that ends the talk and does nothing else, exactly as if it had been picked: its words are said, and 9.32 holds after it. CIRCLE never chooses an answer that acts, nor one that does not end the talk; where there is none that only ends, CIRCLE chooses nothing and one line says so for 3 s. While somebody speaks, CIRCLE does what CROSS does. The row of keys names CIRCLE only where it leaves the talk. Looking ahead for that changes nothing: a line by chance comes as it would have without the look | TESTED. Test: `circle_leaves_a_talk_by_an_answer_that_only_ends`, `circle_never_chooses_what_acts_and_says_so`, `circle_does_what_cross_does_while_somebody_speaks`, `the_keys_name_circle_only_where_it_leaves`, `circle_leaves_and_the_same_talk_does_not_begin_at_once`, `looking_ahead_draws_no_number_that_stays_drawn` |
| 39.5 | From the first picture of a talk to its last, with no menu in between, each picture has the box, and between two pictures the view does not jump because the box is missing. A new sentence draws its first part (`part` 0 if `said != m.said`), new answers draw with the first one marked, and while a page follows a line (`speaking` 2 or 3) the last words stay with their plate without keys; what a press means stays as in 39.4 | TESTED. Test: `every_frame_of_a_talk_draws_its_plate_and_fresh_answers`, `talk_to_trade_and_back_keeps_plate_without_keys` |
| 39.6 | Where no answer ends the talk the farewell is offered, however many others there are: of fourteen the last makes room. An answer's own list of answers stays as it is | TESTED. Not asked: somebody who has no farewell. Test: `a_farewell_finds_room_among_any_number_of_questions` |
| 37.1 | The look begins slowly: behind the dead zone at nothing, small pushes squared, a whole push at a twelfth rising to all of it in `0.4 s`, begun again when let go or turned back; by the clock, not by pictures. Only the look is slowed. The pad tells the stick as it is pushed apart from the look (`Input::push_x`, `push_y`), and what is read at once and is no turn of the view takes the push: the flick that changes the enemy of a lock (62.1), and the turning of one's own body in the page of looks (9.33). A pad that was gone begins the rise again, and its time with it. Only the pad asks (`runtime/core/stick.h`); the errands keep their digests | TESTED; the pad's file is not compiled for the console. Test: `the_look_begins_at_nothing_and_small_pushes_are_squared`, `a_whole_push_begins_slowly_and_rises_to_the_whole_in_four_tenths`, `a_tap_of_the_look_turns_at_most_one_degree`, `a_push_of_a_second_turns_four_fifths_of_what_a_key_turned_before`, `the_look_turns_the_same_at_30_and_at_60_pictures`, `in_a_page_the_right_stick_turns_nothing`, `the_pad_reads_the_stick_through_the_look`, `the_pad_gives_the_push_of_the_stick_apart_from_the_look`, `a_flick_of_the_stick_while_l1_is_held_switches_at_once`, `in_the_page_of_looks_the_right_stick_turns_the_body_as_before` |
| 37.2 | The cross aims while L1 is held and a gun is out: without a lock 6 degrees a second, after 0.4 s 20, whatever the option of turning; with a lock the next enemy on that side, and along the body; it changes no weapon, eats nothing, waits for nothing; the time a way is held counts only while it aims. Only a pad's cross (`Input::from_pad`): the errands keep their digests | TESTED. Test: `while_l1_is_held_the_cross_aims_without_a_lock`, `with_a_lock_the_cross_goes_to_the_next_enemy_and_along_the_body`, `while_l1_is_held_the_cross_changes_no_weapon_eats_nothing_and_waits_for_nothing`, `in_a_page_the_cross_is_the_page_s`, `the_time_a_way_of_the_cross_is_held_counts_only_while_it_aims` |
| 37.3 | R3 changes between running and walking: walking is as with the stick pushed half way, 115 units a second where a whole stick gives 230, on top of all that slows today; a smaller push stays as it is; who carries too much is not slower still. One short line says which, as the sign of sneaking, and hides as it hides. It ends when a game is loaded or a new one begins, and nothing of it is in a save. The errands keep their digests | TESTED. Test: `r3_changes_between_running_and_walking`, `a_short_line_says_whether_it_is_running_or_walking`, `walking_ends_with_a_load_and_a_new_game_and_is_in_no_save`, `the_short_line_of_walking_is_drawn_as_the_sign_of_sneaking`, `the_hint_of_l1_and_a_page_of_buttons_tell_of_the_cross_and_of_r3` |
| 37.4 | A little help without the lock: only if the option of the lock is on, only for what the player's gun shoots, only for a pad's input, and not in the aiming with the world standing still. A living enemy who fights the player and can be seen, whose body's nearest place is within 1.5 degrees of the line of the shot, in reach of the gun and before what is solid, with nobody else and nothing nearer to the line in front of them: the middle of the shot goes to the nearest place of their body that can be seen. The spread stays as it is. On the crosshair already, or beyond 1.5 degrees, nothing moves; never to a friend, never through a wall, never to somebody who is no enemy yet. The lines cast to find the place are the shot's own, not among the 24 of a step (11.38). The errands keep their digests | TESTED; MEASURED. Test: `the_middle_of_a_shot_goes_to_the_nearest_place_of_an_enemy`, `nothing_is_done_on_them_or_beyond_a_degree_and_a_half`, `never_to_a_friend_to_who_is_no_enemy_or_to_a_body`, `never_through_a_wall_or_past_what_is_nearer_to_the_line`, `nobody_else_is_nearer_to_the_line_in_front_of_them`, `only_what_is_in_reach_and_only_if_the_option_says_so`, `not_while_the_lock_has_them_and_not_in_the_aiming`, `not_for_what_a_bot_writes`, `of_many_pellets_the_middle_goes_a_little_into_the_body`, `a_thousand_shots_before_and_after_standing_and_walking`, `hits_fall_as_the_crosshair_leaves_the_middle_of_the_body` |
| 48.1 | What a disc says before its opening film belongs to the disc, as its two names do: the engine knows no game. It is in the style file (`format/style.md`): 0 to 4 pages, each a time in tenths of a second from one second to a minute, a large sentence and a small one under it. Word 52 is `pages_offset` (on 4, 0 with no pages), 56 is `pages`, and 60 is `aim_name_offset` (0 when absent). Every sentence is bytes 32..126 with a 0 at its end, before the sheet. `style_check` refuses invalid/out-of-bounds pages or aim names. Version stays 1. Kilnlight writes none. The player's disc writes three pages (`fnvps2`: `PAGES`) tested to fit (`<= 2` large lines, `<= 3` small lines) | TESTED. Test: `style_pages_are_checked_before_use`, `pages_are_written_as_the_engine_reads_them`, `every_page_of_the_disc_fits_in_its_lines` |
| 48.2 | The pages are shown only after New game, before the film, with a film on the disc or without, and never before Continue or Load. A disc without pages shows nothing and loses no picture and no time, so the errands keep their digests. Each page counts in whole microseconds from one reading of the console's clock to the next (read before each picture is made and waited for), fades in/out in a third of a second inside its time, and CROSS or START (released since the page began, after 1 s) ends that page a third of a second later. Steps live in `runtime/core/pages.cpp` | TESTED. Test: `pages_go_by_the_clock_and_a_button_after_a_second`, `who_presses_nothing_gets_through_the_pages_by_the_clock`, `the_console_shows_the_pages_by_its_clock_after_new_game_only` |
| 48.3 | A page is one large sentence and a small one under it, centered on a black full-screen quad (`640 x 448`), wrapped in 544 px (at most 2 large lines and 4 small lines), 12 px apart, using style colors with alpha `0x80 * light` | TESTED. Test: `a_page_is_drawn_within_the_edge_on_black` |
| 49.1 | The title has a fourth row, Options, after New game, Continue and Load. It opens the page of the pause over the title, the same page word for word; CIRCLE goes back to the title with the mark on that row, and START goes back too, turning nothing. A new game begins with exactly the options that the title showed, the view among them, whether a game was begun before or not; after Continue or Load those of the save hold, as before; a game left for the title keeps its options there. The rows end where they ended when there were three and grow upwards, so that with the line "There is no game yet.", under the list of saves and without a picture everything stays within the edge; the memory card's word is not drawn over the page of the options. No save changes its form, and the errands keep their digests | TESTED. Test: `options_are_at_the_title_and_a_new_game_begins_with_them`, `the_title_with_four_rows_fits_within_the_edge`, `a_new_game_over_another_begins_with_what_the_title_showed`, `random_presses` |
| 50.1 | The pictures behind the title lie in `TITLES.DAT` (`format/titles.md`), little-endian and never packed, version 2. Sector 0 holds `TITL`, version 2, how many pictures (0 to 32), how many from the first are for the title by chance (0 to count), 32 entries of (first sector, CRC-32 of first 132,096 bytes), then at 272 how many save places (0 to 443), zero u16, and entries of (place u16, picture u8, zero u8) strictly rising, rest zero. Each picture begins on a sector and is 65 sectors (256 RGBA colours with A = 0x80 in GS room order, 512 x 256 texels, zeros). `runtime/core/title_pic.h` (`title_pic_check_header`, `title_pic_check_data`, `title_pic_for_place`) validates sector 0, CRC-32, and place lookup before anything is used, never stopping on damage. Kilnlight's disc has the file | TESTED. Test: `titles_file_is_laid_out_as_the_format_says`, `titles_cpp_check_takes_what_is_written_and_refuses_damage`, `titles_cpp_check_survives_damaged_files`, `the_disc_of_kilnlight_has_the_pictures_of_the_title` |
| 50.2 | The converter draws each picture on the PC from the player's own rooms and land (`fnvps2/src/titles.rs`: `VIEWS`, 19 opening views: 8 outdoor + 4 indoor `Shown::Chance`, 7 indoor `Shown::Place`; `TRIAL` kept for Kilnlight/tests). A view matches the console's angle of view on 4:3, cutting at 6 units as the console does, >= 3 x 3 samples per texel, light/haze/sky/horizon band per hour as in 34.1 to 35.7, no people/hand/letters, one 256-colour palette with mild dithering and no bands in a sky, bit-identical across PCs and thread counts (no platform sin/cos/pow). All views together take <= 20 s and <= 300 MB. `fnvps2 views <files> <out>` writes before/after PNGs | TESTED. Test: `a_title_view_has_the_angle_of_play_on_its_texels`, `a_title_texel_is_the_mean_of_4_by_7_samples`, `a_sky_in_a_title_view_has_no_bands`, `title_views_are_the_same_bytes_with_any_threads`, `title_drawing_uses_no_sine_or_power_of_the_platform`, `title_views_have_the_light_haze_and_sky_of_their_hour`, `views_command_writes_every_view_before_and_after_the_palette`, `title_views_take_under_20_seconds_and_300_megabytes` |
| 50.3 | What cannot be drawn is left out, with one note for it: a place that is not on the disc, an eye inside a wall or under the ground, and a picture that is nearly all of one colour. When no view is left, the file has 0 pictures. It never keeps a disc from being made: where the disc's list of files has no room for `TITLES.DAT`, the disc is made without it and one note says so | TESTED. Test: `views_that_cannot_be_drawn_are_left_out_with_one_note`, `a_full_disc_leaves_out_the_titles_and_is_made` |
| 52.1 | `iso::plan_ps2_disc` allows a root directory up to 2 sectors (`4,096` B) only when both `SYSTEM.CNF;1` and `<boot>;1` lie completely in sector 0 (`offset < 2,048`); `iso_pvd_root` validates PVD block size `2,048` and root LBA/size both-endian (`2,048` or `4,096` B); `iso_dir_find` scans one sector rejecting lying lengths and LE!=BE mismatches, skipping directories and multi-extent entries; `disc.cpp` falls back lazily to PVD sector 16 and root sector 1 after `sceCdSearchFile` misses | TESTED. Test: `two_sector_root_allowed_when_system_cnf_and_boot_stay_in_sector_0`, `two_sector_root_refused_if_boot_or_system_cnf_spills`, `root_over_two_sectors_refused`, `iso_dir_reads_two_sector_root_and_rejects_corruption` |
| 52.2 | When Title opens, the card listing is requested once (outside bot mode); Continue is bright when `can_go_on` or `title_has_save` is true; pressing Continue without a waiting game loads the newest `Found::GOOD` save (even beside damaged or other-version slots) or queues during background listing and forwards exact Load errors (`NO_CARD`, `NOT_FORMATTED`, `NO_SAVE`, `DAMAGED`, `OTHER_VERSION`) | TESTED. Test: `title_continue_with_save_and_cursor`, `title_continue_loads_newest_good_and_queues_during_listing` |
| 52.3 | Title opens with the cursor on Continue when `can_go_on \|\| title_has_save`, else New game; Pause -> Leave sets `can_go_on = true` before opening Title; late background listing moves the cursor to Continue only when `!can_go_on && !title_touched && ask == ASK_NOTHING`; leaving `ASK_LOAD` restores `card_from`; preview shows the waiting game's place on Continue when `has_waiting`, else newest good save's place | TESTED. Test: `title_continue_with_save_and_cursor`, `title_save_place_selection_fallback_and_fade` |
| 55.8 | A point of the net is the fine head's own point, with its place on its bones, its movements with the mouth and the lids, its colour and its part of the body; only what the net raises, what is covered, and the neck's rim stand elsewhere, by as much as is said here. Nothing gives it up later | TESTED. Test: `a_net_takes_its_points_from_the_fine_head_with_all_they_have` |
| 55.9 | Both halves are each other's image, and every triangle looks out | TESTED. Test: `both_halves_are_images_and_look_out` |
| 55.10 | Where the layout is cut there is one place and one light on both sides, so no gap opens; every edge but those of the rims has two triangles. The neck's rim goes 0.4 units down and 0.08 in, under the body's, which is reduced by itself | TESTED. Test: `no_gap_opens_where_the_layout_is_cut`, and for the neck `a_net_takes_its_points_from_the_fine_head_with_all_they_have` |
| 55.11 | Between its points the net is lit as the fine head is, and one point in a dent does not darken the large triangles around it | TESTED. Test: `the_light_is_that_of_the_fine_head` |
| 55.12 | A head with another layout, other triangles, or halves that are not alike keeps the way of before, and nothing of it has changed | TESTED. Test: `another_head_is_left_as_it_is` |
| 55.13 | Skin with hair, a hat or cloth close over all of its surroundings lies 0.25 units deeper, and with cloth over them 0.8, as those are reduced by themselves. A rim, what moves, and skin where the hair ends do not | TESTED. Test: `skin_under_hair_lies_deeper_but_no_rim_and_nothing_that_moves` |
| 55.14 | The nets themselves are whole: no triangle twice, none that is a line, two rims in a half, 636, 404 and 190 triangles; a file that is no net is refused | TESTED. Test: `the_net_of_people_is_whole`, `a_file_that_is_not_a_net_is_refused` |
| 55.15 | A head gets the largest net that its share of triangles allows, and keeps the way of before if none fits. With a net no body has more triangles or bytes than without it | undone: only `#[ignore]` test `people_who_are_seen_from_near_have_the_net_and_no_triangle_more` (needs the game; green on the 31st with four people in three sizes), and measured on the files of the opening: nobody has more triangles or bytes |
| 55.16 | What is worn is held against the game's own head, from ahead and from 45 degrees on both sides: how much of the bare face and of the eyes is behind it, and how much skin shows that the game has covered. The game's own cloth is right against itself, and what lies behind the skin covers nothing | TESTED. Test: `what_lies_over_a_face_is_told_and_what_should_but_does_not` |
| 55.17 | Bare is skin that is seen from one of the three sides and has nothing over it; within 1 unit of a rim it is not said, as what is worn needs an edge | TESTED. Test: `bare_places_are_close_together_and_not_at_the_rim` |
| 55.18 | Where what is worn, and has no brim (55.20), covers more than 1 % of the bare face it is cut free of it, and a hood and a hat get up to twice their triangles, taken from the body, until it is less or nothing is better. What was cut is taken only if at least 30 % of what was wrong is gone: else a smoother rim, or goggles that are one with a hat, are worth more. The skin stays closed and in its budget | TESTED. Test: `a_hood_leaves_the_face_bare_that_the_game_shows`, which finds the fault in what is made without it |
| 55.19 | The shade of what is near is kept from the mouth and from under the nose, and both cheeks have it alike: a person looks along +y in the pose the files were made in, and the sides are along x | TESTED with the mask that `paint` itself uses. Test: `the_shade_is_kept_from_the_mouth_and_lies_on_both_cheeks_alike` |
| 55.20 | What has a brim (it is wider than the skin of the head by more than 3.5 units on both sides, from the middle of that skin upwards) is never cut free of a face: it has the shape and the triangles that it had without a net | TESTED. Test: `a_hat_with_a_brim_is_made_as_ever` |
| 57.1 | Of the new land, what differs from the place before does not change at once (`LandBatch::fade`, `terrain_fade`): what comes is mixed in over what was there, and only when it is whole does what went for it begin to vanish. They take `FADE_TURNS` turns of `FADE_PART` pictures, so that at most two turns are drawn twice at a time; the ground that was there goes in the last turn, when all that comes is whole, because its edges fit no other ground. After `FADE_ALL` pictures nothing of the place before is drawn. In the middle the heaviest look costs at most a quarter more than the heavier of both places alone | TESTED. Test: `nothing_goes_before_what_comes_is_there`; the last on the trial file, `shapeland::a_picture_draws_what_is_seen_once` |
| 57.2 | While it fades, what stays and what comes are exactly the place as it is alone, and what stays and what goes are exactly the one before, except glass and what adds light, which change at once. What both places have stays as it is: nothing is drawn twice. For this the things of a place stand in it by their numbers, rising (`fades_go` goes through both places at once). What stands in for each other has the same turn (`fades_turn`): all levels of a thing, and all that stands in a cell of which one of the places has the merged tile. Of each such group what is new or what was there is drawn whole at every picture, and so is all the ground of the one or of the other | TESTED on the trial file. Test: `a_fade_has_both_places_and_nothing_else` |
| 57.3 | When the pictures of both places do not fit in graphics memory (`LandTable::room`), or those of the new one alone do not, or there is no room in the table, nothing fades: the new place is drawn whole at once | TESTED on the trial file. Test: `a_fade_has_both_places_and_nothing_else` |
| 57.4 | All units that something is drawn from are in the store at every picture, also those of the place before until they have gone (`LandTable::going`, `roam_fade`), and what a table draws from that is only half made | TESTED on the trial file. Test: `what_goes_stays_in_the_store_until_it_has_gone`, `what_a_half_made_table_draws_from_stays_in_the_store` |
| 57.5 | The chain of a picture draws every batch of the land's table that is seen once: whole when its part is whole, mixed with exactly its part while it fades, and not at all when it has none; with its own picture, at its own place, what goes a little farther away; what is mixed knows of the haze as all else does, and in the haze what mixes by itself (glass, dirt, what adds light) still does and nothing else. Every batch of the table is seen in one of the looks all around | TESTED on the trial file, by a reader that follows the chain as the DMA does (`land_draw`). Test: `shapeland::a_picture_draws_what_is_seen_once` |
| 57.6 | After the fade's part of the chain, mixing is again what the packets say (`PRMODECONT`); the chain is never longer than what is set aside, and its sum (`chain_sum`) goes through all of it, over the jump too | TESTED on the trial file. Test: `shapeland::a_picture_draws_what_is_seen_once` |
| 57.7 | Whoever stands still sees at last everything as the place wants it, and nothing that stands in for it, whatever came while a table was being made and whichever table was given up before it was done | TESTED on the trial file. Test: `who_stands_still_sees_all_as_it_is_wanted` |
| 57.8 | Where two patches of the ground meet, each as coarse as it likes, neither lies higher than the other by more than one unit (`fit_edges`). While one place passes over into the next this holds at every picture for the ground of the one or of the other, among what is drawn whole: the edges of what both have turn only when all that comes is whole (`terrain_edges`, `roam_edges_due`) | TESTED on the trial file, all points of all borders of a place; and at every picture of 59 changes. Test: `every_place_is_there_and_has_no_gaps`, `the_ground_has_no_gaps_while_it_changes` |
| 57.9 | With the console's store (`ROAM_STORE`) and the drive of `map.md`, M4, whoever runs is more than one place ahead of what is drawn for at most 0.02 % of the time, and never waits longer than 4 s for a place | TESTED on the trial file, 64 walks of three minutes; music and speech are not in it. With both beside it all the time, a slow drive (160 ms for each far seek) and the player's own speed, 3,072 walks over the town's land: 0.003 %, and in 154 hours four waits of more than 4 s, 7.7 s the longest; so with such a drive the 4 s do not hold. With speech read 16 KiB at a time it was 0.038 %, 51 waits and 10.3 s. On the land of 0.1.0, where buildings keep their shape further away (57.20 to 57.22): 0.005 %, eight waits, 5.2 s. With a drive like PCSX2's, 768 walks: nothing late, 1.5 s at most. No real console was measured. The limits were set on an earlier file after 256 walks with 7 MiB: 0.004 % and 2.6 s. Since places leave out what is not seen from them 6 MiB do as well as 7: 512 walks over `TRIAL9`, 0.000 % and 1.7 s. With the longer lists of 12-31 it no longer held (up to 58 s in the town), until the store kept places for them (57.18): 256 walks over the whole land of an earlier disc, 0.003 % and 2.4 s; the walks are half as fast again as the player. Test: `somebody_who_runs_sees_where_they_are` |
| 57.10 | A picture with the new land has one purse of words (`OPEN_WORDS`) for all that no file bounds: the land's batches and places, what is cut, and what the haze changes. The chain is never longer than what is set aside, whatever is in the purse; what it does not pay is left out and counted (`clip_lost`), and with enough in it the picture is the same as with more. At every place of the trial file nothing is left out, and a fifth of what is set aside stays free | TESTED on the trial file. Test: `a_picture_leaves_out_what_its_purse_does_not_pay`, `shapeland::a_picture_draws_what_is_seen_once` |
| 57.11 | Where somebody stands the file has a list of what is drawn, or a place beside it has. Where it has none, also where only this one of a list's sixteen places is missing, one stays with the place that is drawn, nothing more is read for it, and the console counts the picture and how many places away the drawn one is (`roam_off`); a run of errands that is farther than one place outside fails. Whoever comes to stand there first, from a save or after dying, has the nearest place that has a list, up to 16 away | TESTED on the trial file, all 552 ways that lead out of it, three places far, and 138 times somebody comes to stand outside. Test: `outside_of_the_file_is_counted`. The run: `tools/playthrough.py` |
| 57.12 | What was taken outdoors, or is switched off, is not drawn by the new land: the whole thing, in every table that is shown, from the next picture on; all else is drawn as if nothing were gone. What the story draws by itself is not in the file of the new land at all | TESTED on the made-up story, and on the trial file that nothing else changes. Test: `what_is_taken_is_gone_from_the_new_land`, `what_is_gone_is_not_drawn_and_all_else_is` |
| 57.13 | Of the land in pieces the disc has a frame beside the new land: of each piece the sky, and all that is not drawn as it was. It is made from pieces that are kept under a key of their own, in which nothing stands that makes only the new land | TESTED. Test: `a_frame_has_all_of_a_piece_but_what_is_drawn`, `the_key_of_the_land_names_all_that_it_is_made_with` |
| 57.14 | What lies on a surface is drawn 2.5 steps of the depth nearer than it is for each surface under it, up to three (`land_layer`, two bits of the last word of its batch), at every distance, also where it is cut and while it fades, and nothing else is; on the screen it stays where it is. So the file has it half a unit before its surface, not as far as the coarsest step of the depth asks for | TESTED on the trial file, every third of whose batches is marked for it, with one, two or three. Test: `what_lies_on_a_surface_is_brought_nearer`. Not asked: what is cut by the EE, which the reader of the chain only counts |
| 57.15 | What can be taken is in the list of every place less than 1,024 units from it, with all its parts, also where a wall or the ground hides it from the five eyes: who looks round the corner sees it lie there, and sees it gone once it is taken. It is never made one with what it lies on | TESTED. On `TRIAL9` 95 things, 1,872 pairs of a thing and a place within 1,000 units, none missing (`TRIAL8`: 19 of 235 within 150). Test: `what_can_be_taken_is_listed_behind_a_wall` |
| 57.16 | What the lists of two places on opposite sides of a third both have (west and east, south and north, both diagonals), the third has too: the thing or shape with the coarser of the two levels at least, the parts of it that both have, and the patches of the ground, at the step that the third wants. It holds as far as the third becomes at most 3 % heavier by it in its heaviest look, and never draws more than 29,000 triangles; what is largest on the screen goes in first, and what does not fit is left out | TESTED on made-up lists; in the file it is counted, not asked for: missing in the middle 23,246 before, 6,190 after, of them of 100 dots and more 2,750 and 408. Test: `what_both_sides_have_is_in_the_middle_too`, `a_patch_of_the_ground_that_both_sides_have_is_there` |
| 57.17 | Within one cell (4,096 units) a patch of the ground is not drawn with a step whose mean light differs from that of its finest one by more than 8 of 255 in any colour. Farther away each corner has the mean of the ground around it, weighed so that every step is as bright as the ground itself over a large piece of land; one patch by itself can still differ | TESTED on a made-up hillside; in the file, patches that change by more than 8 / 16 / 24 of 255 where one place borders on the next: 4,025 / 1,179 / 216 of 247,044 before, 2,003 / 262 / 70 of 288,208 after. Test: `coarse_ground_is_as_bright_as_fine_ground` |
| 57.18 | The store keeps two places at its end, each as large as the largest list, and only lists may lie in them; what is small comes among what is large only when there is no room elsewhere. So the list of the place where one is always finds room, whatever stays because it is drawn: without it nothing else of the place can come | TESTED against a plain list of what the store holds, and by running over the town and the whole land (57.9). Test: `the_store_throws_out_only_what_may_go`, `what_nothing_can_come_without_always_has_a_place`, `somebody_who_runs_sees_where_they_are` |
| 57.19 | Every place of 512 units on a piece of the ground that the disc has (`LAND00.DAT`) has a list of what is drawn there, also where the game's own people do not walk: the player climbs wherever the ground is not too steep. So wherever outdoors the player gets to, it or the place beside it is drawn. The list is enough for who stands on top of the rocks there as well: of a look round from any spot that one gets to, at most 5 % below the horizon shows nothing | TESTED on a made-up land, and for a disc by the engine's own rules of walking, from its doors to everywhere (`tools/check.py disc`, `all_drawn` and `no_holes`). Test: `test_a_place_where_nothing_is_drawn_is_named`, `test_a_place_from_where_one_looks_through_the_land_is_named`, `who_climbs_looks_from_the_top_of_the_rock`, `some_eyes_are_on_what_the_player_climbs`, `every_place_of_a_piece_of_the_ground_is_drawn` |
| 57.20 | Letters on a wall, and whatever has as clear a picture and another colour than the wall, are never left out of a level and stay where the game has them, as long as more than 400 dots of the console's picture (0.17 %) are theirs; also where the wall has become so coarse that it is not behind them any more | TESTED. Test: `letters_stay_when_their_wall_goes_back` |
| 57.21 | Where the list of a place has room, the coarser level of what people have built, or of a large rock, does not stand there for the finer one before the exchange changes at most 400 dots of the picture, if the finer one shows at least 1.4 (built) or 6 (rock) dots for each triangle more. Nothing else becomes coarser for that. Where there is not room for all of them the rocks give way first, the farthest before the others, and then what is built. A list that is over its budget, or would come over it by this, stays as it was | TESTED on a made-up town. Test: `a_house_keeps_its_finer_level_where_there_is_room`, `who_ends_too_heavy_stays_as_it_was` |
| 57.22 | From the second ring on a level of a thing (no plant, no road, nothing merged) has more triangles than the law asks for where that level changes more than 400 dots, and as many as cost least if 3 dots of a building or 10 of a rock are worth a triangle. Behind the last ring the lightest that keeps the law is still there | TESTED. Test: `a_level_has_the_triangles_that_one_sees`, `behind_the_level_that_looks_right_is_the_lightest` |
| 57.26 | Ground farther away than a cell (4,096 units) has no texture of its own, but it is not bare: it has a grain of 64 x 64 dots that the engine makes, once around in 2,048 units. The grain is grey and 1 on the average, so the land is as bright as without it, and nobody sees where it begins again | TESTED. Test: `the_grain_of_distant_ground_keeps_its_light_and_has_no_edge`, `every_patch_is_made_as_the_format_says` |
| 57.27 | Where the picture of a rock lies over more than 6.4 m and the game has it with 1,024 dots a side, the disc has the most even quarter of it, twice as often, with its relief drawn into it: creases darker, edges brighter, the same whichever way the relief counts. On the average it is as bright as it was, and it goes on over its own border | TESTED. Test: `creases_are_darker_whichever_way_the_relief_counts`, `half_of_it_goes_on_at_its_other_border` |
| 57.28 | Who stands before a plant (nearer than 1,536 units) sees each of its leaves, and each as long as it is: coarser, but none left out and none made larger for others. Farther away one leaf may stand for several, as long as the plant covers no more than 30 % of its dots beside those that the game covers | TESTED. Test: `near_by_a_plant_has_every_leaf_in_its_own_size`, `a_plant_that_is_too_large_breaks_the_law` |
| 58.1 | Who has lost what they wore on the chest, on the head or before the face is drawn without it, in their own face and skin, at the latest eight pictures later, dead or alive, and whichever of the three it was and in whichever order; what comes back to them is seen again. Nobody else changes. While nothing is lost nothing is read | TESTED. Not asked: that the stripped bodies made from the game actually show the bare head or underwear in their own face and skin, which is checked by eye on the disc. Test: `what_is_taken_is_not_seen_any_more`, `the_body_of_another_place_is_not_taken`, `in_a_save_from_before_they_are_dressed_at_once` |
| 58.2 | How somebody lies there is worked out from what they have and is not a state of its own: after coming back or loading they lie as they were left, and all that is needed for it is read before the first picture; through a door it is read in the black pictures at the beginning | TESTED. Test: `it_is_so_when_one_comes_back`, `in_a_save_from_before_they_are_dressed_at_once` |
| 58.3 | At most six such bodies are in memory: those that are there and are needed, then the nearest, then those that were needed before. One for which there is no room is asked for once, and whoever needs it stays dressed. With more than six around, one gives way to another at most every 20 seconds, for the game stands still while it is read; what is taken from somebody does not wait for that | TESTED for what is asked for. Not asked: that 1 MiB stays free on the console, which measures it in `free_kib`. Test: `what_does_not_fit_is_asked_for_once`, `who_turns_about_among_many_does_not_wait_each_time`, `what_is_taken_does_not_wait` |
| 58.4 | Such a body stands on exactly the bones of the dressed one and has its movements, so every pose fits, also of who falls; a file in which one does not, or which is cut short or points outside, is refused when the disc is made | TESTED. Test: `a_file_that_does_not_belong_to_the_casts_is_refused`; with the game's people (`#[ignore]`) `what_is_left_of_somebody_stands_on_their_own_bones` |
| 58.5 | No child and no creature has one | TESTED with everybody the game knows, whenever a disc is checked. Test: `nobody_undresses_a_child_or_a_creature` |
| 55.21 | Glasses, with a hat or without one (a piece ahead of the middle of the head, no wider than it, that covers both eyes, or several of one picture that do so together, like rims of wire; not goggles pushed up, a brim or a hood) are a band of their own before the eyes, for heads that wear a net: 8 triangles and, with a strap or arms, 4 more, with a picture that is as high as all that is on it and open where the game's glass is, so one sees the eyes behind it. A hat over them gets 80 triangles instead of 64, and the body has all of that less: nobody gets more triangles. In one lump with the hat they were a brim down to the nose and two blots, and glasses of wire a grey bar over the eyes | TESTED. Test: `one_looks_through_goggles_that_are_worn_with_a_hat`, which is red on what is made without it, `only_what_is_before_both_eyes_is_glasses`, `glasses_of_wire_are_whole_and_leave_the_eyes_free` |
| 55.22 | One of many (a body of less than 800 triangles, whose mouth never opens) has a net of 190 triangles of its own: its lips are one skin without a hole, what would be behind them is left out for it, and a beard over them does not move. Nobody else gets that net, and the body has 20 triangles less, so that no file is longer than with the head of before | TESTED. Test: `the_net_of_people_is_whole`, `what_is_behind_lips_that_never_open_is_left_out`; with the game's people (`#[ignore]`) `people_who_are_seen_from_near_have_the_net_and_no_triangle_more`, red on what was made before |
| 55.23 | On the finished sheet both openings of glasses are one shape of at most 8 straight sides and its image, the frame around them has straight sides too, and what an edge crosses is open in part, so that a mixed picture has the edge where it belongs; a wire is drawn 1.4 texels broad, without a gap. No triangle and no byte more. Where there are no two openings that are alike, nothing is touched | TESTED. Test: `the_glass_has_straight_edges_and_both_are_alike`, which finds the fault in the picture it is given, `glasses_of_wire_are_whole_and_leave_the_eyes_free` |
| 55.24 | Of cloth that has an outside and an inside (less than 2 units apart, facing away from each other, together in every pose) only the side from which more of the way out is free goes into the reduction, and nothing goes in twice: the console draws each triangle from both sides. Both together have no hem, so the reduction folds them up at no cost and gives them most of the triangles: skirts were lost. What is thicker, comes apart in a pose, is a hand or is skin keeps both. Of a closed skin this is only asked of what hangs by itself (55.38), and not at all of animals and arms before the own eyes; so 55.25 and 55.26 are now for hats and for whoever no closed skin can be made for | TESTED. Test: `a_skirt_of_two_sides_is_not_lost`, whose first half is what was made before and has the fault, `the_outside_of_a_cloth_stays`, `what_is_thick_or_comes_apart_keeps_both_sides` |
| 55.25 | What lies less than 5 units under cloth that faces the same way is drawn in after the reduction until it is that deep, by at most 0.3 of how thick it is there and half of the way along the surface to where it is seen; what is seen stays where it is. Both lose other points in the reduction, and what is under came through as dark holes | TESTED. Test: `what_lies_under_cloth_does_not_come_through`, whose first half is what was made before and has the fault |
| 55.26 | What is made of somebody in layers is held against the game's own model by what one sees: from ahead, from behind and from both sides, 200 dots high, where is something of the outline gone by more than 3 dots, and where is a colour that the game shows nowhere within 4 dots. If that is more than 0.5 % of the outline from any side, it is made again with only those sides of a cloth as one that are at most 1 unit apart, and with all as the game has it, and what has least wrong is taken: so nobody looks worse to the judge than without 55.24 and 55.25. Hats, caps and masks are made in the same three ways and chosen so, but the worst of the four sides does not count: from there one sees into a mask, which nobody does when it is worn. The distance to the surface does not find such faults, as legs are near a skirt | TESTED for the judge. Test: `the_judge_sees_a_lost_leg_and_another_colour`, and for hats `the_inside_of_a_mask_does_not_come_through`, whose first half is what was made before and has the fault; what it says of the game's people: only `#[ignore]` test `nothing_large_is_lost_of_anybody` (needs the game: the looks and people it names, at most 2.5 % gone and 5 % of another colour, from every side), red on what was made before |
| 55.27 | What is worn on a head and is one closed skin with it, a helmet with goggles, a hat with a brim, is painted from six sides, each part of it from the one it faces, that from ahead being the largest, and not from one place in its middle, from where a brim is a line. So nowhere it has four times as many texels one way as the other. What lies under something else there has a picture of its own. A hat takes its colours only from what the game has as hats, a hood under it only from what is no hat, and not from a side that faces away. From where a place is looked at depends on the place alone, so there is no step where two sides meet. The texels it gets more come from the chest, at most 0.4 of what that counts, never from a face: all together count what they did, and no sheet, triangle or byte is added | TESTED. Test: `what_is_worn_on_a_head_is_not_pulled_long_and_has_its_own_colours`, red on what was made before (19 % pulled long, no place of the hood in its colour), `a_place_has_the_same_colour_in_both_pictures_that_meet_there`, which shows the step without it, `the_texels_of_a_helmet_come_from_the_chest` |
| 55.28 | A net that `headnet` looks for has no hole, covers nothing twice and turns no triangle over; every fine head that it was looked for on lies near it, and the converter's reader takes it. The far, middle and talk nets of the converter came out of it again byte for byte on 1 January 2027, over 300 heads of the player's copy | TESTED on a barrel made by formula. With the game: `the_far_head_comes_out_again`. Test: `a_barrel_gets_a_net_without_holes` |
| 55.29 | The player has a drawn face too: the share of his triangles that is for the face is at least the smallest net that a talking face can have | TESTED; that the net then fits all eight looks is asked with the game, by `every_look_of_the_player_has_a_drawn_face`. Test: `the_players_share_is_enough_for_a_drawn_face` |
| 55.30 | Flesh is only in the middle of the end that a skin has at the neck: 2.5 units around it are cloth, and 1.5 of what is worn on a head | TESTED with our own figure. Test: `flesh_is_only_in_the_middle_of_an_end` |
| 55.31 | Who has a weapon out holds it as its kind is held, standing, walking and in the air, the player as well as others. Whoever has no such movement for the kind has one for all. From one kind to another the hands go, they do not jump, and the legs go on | TESTED with our own figures, for a gun and a poker; with the game it is asked that people have all ten ways and that they differ (`people_hold_each_kind_of_weapon_in_its_own_way`), and that the few poses kept of each are enough (`few_poses_are_enough_to_hold_a_weapon`). Test: `each_kind_of_weapon_is_held_in_its_own_way` |
| 55.32 | Round a neck, where one looks at who talks, the picture of the clothes is finer than elsewhere and is seen from ahead and from behind, not wound round the body | TESTED with our own figure. With the game, eight people beside the originals, 2 January 2027: the collar from ahead is 17.9 of 255 apart where it was 18.2, from behind 9.5 where it was 9.9, in a talk 15.1 where it was 15.4; from the side 11.3 as before. Test: `round_a_neck_the_picture_is_finer_and_seen_from_ahead_and_behind` |
| 55.33 | An arm or a leg is of one piece with the trunk, so nothing opens where it bends. Where it comes off both sides have an end: flat, red, closed with the rest of its side, and nowhere else is anything red | TESTED with our own figure; with the game `everybody_outdoors_wears_a_closed_skin`, which only runs when it is asked for, asks the same of each arm and leg of four people at 600, 1,000 and 1,600 triangles. Test: `a_limb_is_of_one_piece_with_the_trunk_and_both_have_an_end_where_it_comes_off` |
| 55.34 | Two legs are two legs, also where the cloth of one touches the cloth of the other or is in the same place, and what faces the other leg moves with its own. But a slit in one side of a skirt is no space between them: that is only where one sees through from ahead to behind | TESTED with our own figures: legs half a unit apart, touching, and half a unit in each other; a skirt that is open in front. Test: `two_legs_that_touch_are_two_legs`, `a_slit_in_a_skirt_is_no_way_between_the_legs` |
| 55.35 | Who sits in a skirt shows its inside from below: it is as dark as the inside of cloth, and not a bright sheet between the legs. On the outer side of a leg it takes twice the distance, for there is skin close to a knee | TESTED with our own figure. Test: `from_below_a_skirt_is_dark_inside`, `a_leg_is_dark_where_it_looks_to_the_other_one` |
| 55.36 | Two arms or two legs share a picture only if their mean difference is under 12 of 255 and fewer than 6 % of their 4 x 4 texel squares differ by more than 30 of 255, so nothing large on one alone (as a band or a torn sleeve) is lost. That one is cut off higher than the other does not count | TESTED. Test: `unlike_distinguishes_matching_and_different_limbs` |
| 55.37 | A trunk that the game leaves open under a skirt is as full as any other: the air from outside does not come up into it | TESTED with our own figure. Test: `a_trunk_that_is_open_under_a_skirt_is_there` |
| 55.38 | Large cloth that hangs by itself and is thinner than a skin can be, as a cloak, stays as a sheet of one side with the game's picture, and the skin is closed without it. Seams, tips and straps, less than 150 square units of somebody in all, go. The light falls on it from outside, whichever side of the cloth is left | TESTED with our own figure, a cloth of one side and one of two. Test: `a_cloak_hangs_behind_a_skin`, `a_sheet_of_the_skin_has_its_own_light` |
| 55.39 | Skin that comes through cloth, or through a seam of a unit or less, has the colour of the cloth. Skin beside cloth stays bare, as between two straps | TESTED with our own figure: a patch of skin over cloth, a seam, two straps three units apart. Test: `close_cloth_hides_poking_and_seam_skin_without_covering_bare_chest` |
| 55.40 | Cloth has two sides in one place, and the inner one may have another picture. The skin has the colour of the side that one sees from outside; what faces away counts only where nothing else is | TESTED with our own figure. Test: `cloth_has_the_colour_of_the_side_that_one_sees` |
| 59.1 | From the window one chooses the game's folder (refusing any without the game), where the disc image goes (never inside a game folder and never over another program's file), and how hard the PC may work: gently (half of the processor's threads, at least 1), as fast as it can (all threads, no limit), or a chosen count from 1 to the PC's threads (defaulting to gently). Every valid choice makes a command that `fnvps2 opening` accepts with the same game, output and thread limit | TESTED. Not asked: the Win32 controls in `window_shown.rs` (file pickers, radio buttons, slider, default selection of gently on open, and disabling inputs while running), which are Windows-only and not driven by automated tests. Test: `every_pace_choice_makes_a_valid_opening_command`, `the_command_is_one_that_the_program_takes`, `a_pace_is_a_number_of_threads`, `a_place_for_the_image`, `nothing_is_written_in_a_game_folder` |
| 59.2 | Before the work begins, the player is told the time (one to two hours on ten cores or more the first time, minutes after), the memory needed (up to about 5.5 GB), that about 4 GB of disk space are needed (and refused when free space is below what will be written), and that stopping is safe. Before starting, the player is warned when on battery, when total memory is below 6 GB, or when free memory is below 5 GB (total below 6 GB does not also emit the free-memory warning); while running, processor busy share stays within 0 to 100 % | TESTED. Not asked: that `AT_FIRST`, the free-space line, and the warning dialog appear on screen in `window_shown.rs` (Windows-only UI). Test: `warnings_hold_at_the_exact_memory_and_busy_borders`, `who_should_do_something_first_is_told_so`, `too_little_room_is_said_before_the_work`, `it_says_how_busy_the_pc_is`, `enter_alone_makes_the_opening_of_a_game_that_was_found` |
| 59.3 | While the disc is being made, progress parsed from the worker's output stays in 0 to 1,000 thousandths, never moves backward across steps or lists, reaches 1,000 at completion, and ignores unrelated or malformed lines; on completion the actual disc path is taken from the ready line even when renamed, and dialog messages use CRLF endings without a repeated apology prefix | TESTED. Not asked: Win32 progress bar, label, and `MessageBoxW` updates in `window_shown.rs`. Test: `it_understands_what_the_program_says`, `nothing_that_it_says_besides_is_taken_for_progress`, `the_bar_never_goes_back_and_ends_full`, `progress_never_goes_back_across_steps_or_malformed_lines`, `a_message_has_the_ends_of_lines_of_windows` |
| 59.4 | Stopping the work leaves no half-written cache entry or half-written disc image usable: on the next run, our incomplete `.new` cache files and `.part` image files from a cut-short run are removed while every completed cache entry is kept and reused (also when the thread limit changes, because the cache folder and key do not depend on threads), at most one run uses a cache folder at once, and no other program's files are touched | TESTED. Not asked: killing the child process on Stop or window close and assigning the Win32 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` job object in `window_shown.rs` (Windows-only). Test: `stopping_with_one_pace_and_resuming_with_another_reuses_the_same_cache`, `only_whole_rooms_come_back`, `only_one_run_works_in_a_folder`, `damaged_entries_heal_by_themselves`, `what_a_run_cut_short_left_of_the_image_is_taken_away`, `files_of_others_are_kept_and_not_taken_for_cache` |
| 62.1 | A weapon carries up to three mod slots (bits 1, 2, 4; masks 0 to 7). Any mask outside 0 to 7 is refused without mutating state. A part fits only a weapon that names it in `WMI1..3` and only while that slot bit is clear | TESTED. Test: `weapon_parts_mask_and_slot_validity` |
| 62.2 | All 15 mod effects are reckoned in two passes: additive bonuses (`MOD_DAMAGE`, `MOD_CLIP`, `MOD_SPREAD`, `MOD_WEIGHT`, `MOD_CONDITION`, `MOD_ZOOM`, `MOD_SPLIT_BEAM` pellet delta, `MOD_REGEN_SECONDS`) before multiplicative ones (`MOD_RATE`, `MOD_PROJECTILE_SPEED`, `MOD_SPLIT_BEAM` ×1.30 damage and ×B spread when B ≠ 0). `MOD_EQUIP_TIME` and `MOD_VATS_BONUS` are no-ops. No figure is negative, NaN, Inf, or beyond its type (`min_spread >= 0`, `weight >= 0`, `sight_fov >= 1`, `pellets >= 1`, `regen_seconds >= 0.1`). `MOD_SILENCE` sets `SOUND_SILENT` and `MOD_SUPPRESSOR` sets `SOUND_NORMAL` (open: NVForever uses `SOUND_SILENT`); both switch to mod shoot sounds with plain fallback | TESTED. Test: `weapon_parts_effect_examples`, `weapon_parts_oracle_ten_thousand_cases` |
| 62.3 | A modded weapon's cap value is its condition-adjusted base value plus the full `IMOD` `DATA` value of each attached part (condition does not reduce attached mod values), clamped to `UINT32_MAX`. Carried weight uses the weapon's weight after `MOD_WEIGHT` reductions, not below 0 (open) | TESTED. Test: `weapon_parts_value_and_weight` |
| 62.4 | A weapon is scoped iff `SCOPE_HAS` is set and either `SCOPE_FROM_MOD` is clear or an attached mod has `MOD_ZOOM`. Night vision activates iff scoped, `SCOPE_NIGHT_VISION` is set, and interior or night (open: exact night hours). Scope sway radius is `0.5 × max(player_spread, 0) × 5.955 × 1.0 × (attacking ? 1.0 : 0.5)` degrees (open: 0.5 s attacking window) | TESTED. Test: `weapon_parts_scope_night_vision_and_sway` |
| 62.5 | Attaching a fitting part consumes 1 unit of its `IMOD` item without running scripts, sets the slot bit atomically, and cannot be undone; if the bag cannot split a stack, nothing changes. When one gun from an equipped stack gets a part, the hand (`worn`) moves with the modded gun. Before attaching, `weapon_parts_preview` reports the exact before/after figures and value without mutating state | TESTED. Test: `weapon_parts_attach_and_preview`, `weapon_parts_row_identity_mend_and_quick`, `weapon_parts_exhaustive_all_small_bags` |
| 62.6 | Two weapons of the same `Form` with different mod masks (0 to 7) or conditions are distinct bag rows across bag, drop, store, barter, equip, and save. Mending refuses `repaired_cond_q <= target.cond_q`, keeps the target's mods, moves the hand (`worn`) with the repaired gun when splitting an equipped stack, prefers plain unworn donors first, reports `loses_mods` / `loses_hand` when consuming a modded or sole-in-hand donor, and refuses without confirmation. Quick buttons match `(Form, mods)` exactly and update in place when a slotted weapon is modded | TESTED. Test: `weapon_parts_row_identity_mend_and_quick`, `weapon_parts_exhaustive_all_small_bags` |
| 62.7 | Across attach, mend, equip, unequip, drop, take, buy, sell, save, and die/load — including full bag and weapon in hand — no mod part is ever lost or doubled (beyond parts intentionally consumed with a mend donor), bag capacity is never exceeded, at most one weapon is in hand, and every weapon's mask stays in 0 to 7 | PROVED (`proofs/tla/WeaponParts.tla`, `WP-1..WP-10`, 499,177 states) |
| 63.1 | Only the player's deeds count (others' deeds and the player's own death count nothing). Types 0 to 13 match their filters: kills (0 victim list, 1 victim/base, 2 creature_type+1) with weapon skill/anim/list, hits (3: kind 0..3, body part 1..6, optional victim, weapon), discovery (4), use item (5, 9), acquire item (6, 10; putting the same item in a box and taking it out counts each time, open), damage dealt (8 with integer `frac_milli`; open), misc stat (11), craft ingredient (12), scripted (13); type 7 is a no-op (open: body parts 3, 5, 6 and kill weapon fallback) | TESTED. Test: `challenges_all_types_and_filters` |
| 63.2 | `Start Disabled` ignores progress until `UnlockChallenge` (`ChallengeLocked` returns 1 iff disabled and not unlocked; open). Threshold 0 completes at 1 (open). Non-recurring stops at threshold; recurring resets progress to 0 and counts completions until `RemoveRecurringFromChallenge`. Excess progress in one step is dropped (open). Each completion increments misc stat 27 via an iterative worklist (no recursion), and each challenge completes at most once per external event so chains terminate in at most table size | TESTED. Test: `challenges_locking_recurrence_and_stat27`, `challenges_pr28_regressions` |
| 63.3 | Progress notices fire when crossing a multiple of `interval` (if > 0 and not completing), completion notices on completion, in a fixed 8-entry queue holding at most one notice per challenge; a completion notice is never replaced by a progress notice (only by a later completion). During combat, progress notices are suppressed and completion notices pop at most once per 2,500 ms so no fight is covered by messages | TESTED. Test: `challenges_notices_and_combat_throttle`, `challenges_pr28_regressions` |
| 63.4 | Completing a challenge queues a deferred reward (`pending_rewards`) without running any script inside a hit or kill; `challenge_pop_reward` drains one pending reward per call only while the player is alive, numbered sequentially (`times_completed - pending_rewards + 1`) | TESTED, exhaustive small-case event/notice/reward/save/load/death enumeration. Test: `challenges_deferred_rewards_single_delivery`, `challenges_pr28_regressions`, `challenges_exhaustive_small_cases_rewards_and_saves` |
| 63.5 | Counters saturate without wrapping (`progress` at `UINT32_MAX`, `times_completed` at `UINT16_MAX`, `pending_rewards` at `UINT8_MAX`), and negative, NaN, or Inf damage counts as 0 | TESTED. Test: `challenges_saturation_and_finite_damage` |
| 63.6 | Challenge definitions are sorted by `type` (0 to 13) with a 15-entry `bucket_start` table so each event inspects only its matching bucket(s) and unsorted tables are refused | TESTED, 5,000 random deeds against plain Rust reference. Test: `challenges_bucket_lookup_and_oracle_five_thousand_deeds` |
| 63.7 | Across progress, completion, notice delivery, deferred reward execution, dying, saving, and loading, `given + pending = done` always holds (no reward is lost or given twice), non-recurring challenges complete at most once, no reward runs while dead, completion notices are never overwritten by progress, and stat-27 counts every completion | PROVED by TLC (59,150 states; 8 mutants caught, `CH-1..CH-9`). Test: `proofs/tla/Challenges.tla` |

## 1. Coverage
**Definitions.** For a camera, `x, y, z` of a point are its distances right, up and ahead of the eye; `sx` = 333.6 and
`sy` = 389.2 pixels, times 1 + `closer`, which is at most 0.3 while the player aims and at most 4 while aimed fire shows somebody (`play::LENS`). The *view volume* is z >= 6.12, |x| sx <= 256 z, |y| sy <= 224 z. It begins at 6.12 and not at
`VIEW_NEAR` = 6: nobody draws a cut triangle between the two. *Safe* is z >= 6.12, |x| sx <= 0.98 * 2047 z, the same for y.
VU1 draws a triangle whole when all corners have |X|, |Y|, |Z| <= |z| with X = x sx / 2047, Y = -y sy / 2047, Z = 12 - z;
otherwise it draws nothing of it.

**1.1 Every triangle that meets the view volume, in a batch that is sent, is drawn there.** PROVED (reals), if
`clip_lost` = 0.
1. Safe implies drawn. z >= 6.12 gives |12 - z| <= z, and 0.98 < 1 gives the rest.
2. The view volume lies inside safe, as 256 and 224 are less than 0.98 * 2047.
3. `view_leaves` takes the least value of each plane's function over the batch's box. If it says no, all corners are
   safe, and VU1 draws the whole batch.
4. If it says yes, `view_side` sorts each triangle first. SAFE: 0 <= a and |x|, |y| <= a + near at every corner, which are the
   five planes again (planes 1 to 4 are z -+ x and z -+ y, so half of their difference is x or y): VU1 draws it. BEHIND: every
   corner lies before the near plane, and so does all of it: nothing of it is in the view volume. All others go to
   `clip_triangle`. *Untouched*: all corners are safe, so VU1 draws it.
   Otherwise the cutter sends exactly its safe part, whose corners are safe by construction, so VU1 draws that.
   By 2 this holds everything of it in the view volume.

*Called parts.* `view_holds` lets a part through uncut. Its vertices are at + A x with |x| <= reach and no axis of A longer
than one and all at right angles, so |A x| <= reach. For a plane with normal n: n (at + A x) + d >= n at + d - |n| reach >= 0,
because |n| <= 1.032 up to `closer` = 0.3 (a `static_assert`) and `view_holds` asks for n at + d >= 1.032 reach; with more lens it takes the plane's own length and a thousandth. So all are safe points. An object
placed with a scale above one needs its reach multiplied by it.

*Far away.* z is never too large: Z = 12 - z > -z. This also holds in machine arithmetic, since the sums for Z and z are
mirror images and rounding is monotone. It was false before; see "Counterexamples".

*Rounding.* Between "safe" on the EE and "skipped" on VU1 lie at least 0.02 * 6.12 = 0.122 units. Both start from the
same rounded camera, so its error does not count. The EE's test is wrong by at most 12.3 uR (offset 4, sum 8, times
the normal's length 1.02), VU1's by 14 uR. For triangles that are not cut that leaves room up to R = 38,000. Each plane that
cuts moves a corner by 5 uR more, and the ratio costs 4: together at most 56 uR, enough for **R <= 18,000**. With
the products' last bit, halve both. With the strongest lens a normal is up to 1.39 long, and it is R <= 13,000. `view_side` compares two such sums, so it is wrong by at most 25 uR,
less than cutting. TESTED (Z): `coverage_of_rooms`, `coverage_of_large_rooms`,
`coverage_far_from_the_origin` draw random triangles through the real chain and look for holes, with coordinates up to 32,000;
`safe_points_are_drawn_by_vu1` puts points where it is closest and finds 0.3, 1.0 and 4.7 % of the margin used at R = 2,000,
8,000 and 32,000. The errors rarely add up as in the bound.

*Depends on:* vertices lie in their batch's box (ASSUMED for rooms, `room_check` does not look; the same for models);
`tools/test_world_vsm.py` for VU1's program, and a second model of it in `shim_laws.cpp`.

*Limits.*
- `clip_lost` > 0 means holes. At most 96 batches are cut in a frame. No bound on what a room needs is known;
  the engine counts and reports it.
- A triangle between "safe" and VU1's limit is drawn twice. On blended surfaces it is then too strong for as long as a
  corner is within 2 % of the limit.
- Sprites are not cut. One on the screen is drawn whole if its half width is at most 1.65 times its distance
  (224 z + 2.83 size * sy <= 2047 z). The largest smoke, 89 units, may vanish when nearer than 54,
  with the strongest lens when nearer than 270: it is then before the player, and not at who is shown.
- The gun in the hands is not cut either: `the_gun_in_the_hands_is_drawn_whole` (Z) tries all its poses. It is nearer in
  depth than any world farther than 6.21 units (12 / z against 1.92 + 0.48 / 33).

**1.2 The same for parts.** PROVED (reals). A frame maps p to at + A p. `view_local` composes each plane's function with it,
and `view_look` composes the view with the same map, so both sides see one and the same function of p. Nothing needs A to
keep lengths or even to have an inverse. TESTED (Z): `coverage_of_parts`, axes from 1 down to 0.01.

**1.3 Nothing on the screen is left out.** PROVED (reals).
- `view_shows` takes the greatest value over the box; below zero, the whole box is outside.
- `view_misses`: for |p| <= reach, a plane's function at at + A p is at most its value at `at` plus |n| |A| reach. The
  longest normal is sqrt(1 + (389.2/224)^2) = 2.005, and 2.01 is used (`static_assert`); from closer by the planes at the
  sides are divided by 1 + `closer`, which moves nothing to their other side and makes them shorter. |A| <= 1, because the axes are at
  right angles and at most one long: `pose_fighter` turns and shrinks, `step_pieces` makes them square again, and its
  turn has determinant 1 + |spin|^2 dt^2, so the axes never fall together. TESTED:
  `a_part_on_the_screen_is_not_left_out`; the axes in `fights_stay_within_their_bounds_and_go_on`.
- Sprites: the plane's normal along the sprite is at most 1.738, times 1.415 half widths, is 2.46; 2.6 is used.

Rounding: at most 25 uR, which is a strip of 256 * 25 uR / z pixels at the edge of the screen: 0.25 pixels for R = 2,000 at the
near plane, and less than 0.02 at a distance of 100.
*Depends on:* a part's reach, checked by `model_check`.

**1.4 Visible sets.** ASSUMED. `room::visible` finds them by looking from sample points, so what is seen only from between
them can be missing; its own test accepts 1 in 500. Where nobody was expected to stand, the last set stays in use.
Outdoors (`outdoors/src/sight.rs`) it looks from two heights, that of the eyes and that of the camera behind, 45 units apart near walls. Measured by `outdoors sights` at 14,000 places in the town
chosen by chance: 0.002% of the dots are wrong on average, more than 1% of a look at 2 places. In rooms only the height of the eyes is looked from.

**1.5 Actors.** PROVED (reals), if `clip_lost` = 0. The EE puts the points into the room's space, so 1.1 holds for them as for the
room's vertices, with these differences:
- *Called.* An actor whose feet pass `view_holds` with its extent (1.6) lies wholly inside the safe planes: VU1 draws all of it.
- *Listed.* `view_code` judges each point once with the sums of `view_side`: three times 0 is SAFE, three times "behind" is BEHIND, the rest is
  UNSURE and goes to `clip_triangle`, as for the room.
- *Not twice.* Where the cutter sends pieces, the first corner of that triangle in the moving packet is put 100 units behind the eye. There
  Z = 112 and |z| = 100, so VU1 leaves the triangle out. So the narrow space in which a room's triangle is drawn twice does not exist here.

TESTED (Z): `coverage_of_actors` with random skins in random poses, up to 30,000 from the origin: 1.3 million points seen, each triangle at most once whole
and never both ways, each with its own texture. `people_who_share_a_file` get the same picture as people with a file each.

*Depends on:* the packets of an actor are not written while the console still draws from them: 17.1.

**1.6 No pose reaches farther than `actor_extent`.** PROVED (reals). The origin of a bone is at most as far from its parent's as the longest place
that the file has for it, so at most the sum of these along its parents from the feet, whatever the turns; a blend of two places is no longer
than the longer one. A point is at most as far as its places in its bones plus that, each times its share. `reach` in the file is
less (it holds for the animations as they are), and is not used, because a head that turns or two animations that are mixed can pass it.
Then 1.3 applies with this radius and no turn. TESTED: `an_actor_on_the_screen_is_not_left_out`, an arm stretched to its full extent just inside
the edge of the screen, 4,000 times.
*Depends on:* the caller does not move bones apart: places come from the file's animations.

**1.7 Things** (`Scene::things`) are parts of a second models file and go through `part()` like the engine's own. TESTED: `coverage_of_things`.
*Clear panes.* The last batches of a part whose texture is mixed with what is behind it are its panes. They are drawn after everything solid and after the glass of the
room itself, before what only adds light, and leave the depth as it is; so a pane hides nothing, neither of its own thing nor of another. Panes of two things that lie one
behind the other are mixed in the order of the things, which can be the wrong one. What is in somebody's hand is drawn without its panes, so the converter gives it none.
TESTED: `clear_panes_of_things_come_after_everything_solid`, 100 scenes of 12 things, each triangle in its place. Broken on purpose: panes drawn with the solid batches. It
was noticed.

**1.8 Menus.** TESTED by `quads_are_drawn_in_order`: 42,000 random quads, read back from the chain, are what `quads.h` says, in the order of
the list. So a panel hides what comes before it. *Sharp letters:* pixels count 640 across, the picture has 512 dots. Every edge is put on a
whole dot, the nearest. A letter takes a dot for each texel, and its coordinates begin half a texel in, so each dot shows
the middle of one texel, and bilinear filtering mixes nothing: `letters_are_sharp_and_in_their_places` for all 224 characters in both sizes.
`dots_of(pixels_of(d)) = d`, because pixels_of is wrong by at most half a pixel, which is 0.4 dots: `dots_and_pixels`.
*Not promised:* a quad that is on the screen but reaches more than 1,700 dots or lines beyond its corner is left out and counted (`quads_lost`).

**1.9 Lines.** `lines_hold_the_text_and_keep_to_the_width`, 108,000 lines of random text: between two lines only spaces or one line end are left
out; no line is wider than asked, unless it is a single character; and the first word of a line had no room in the one before.

**1.10 Light on people.** TESTED in `corecheck/tests/light.rs` with the PC's rounding and the console's.
- `every_point_is_as_bright_as_the_simple_sum_says`: 400 random actors in random poses and lights, each point against the sum in double
  precision with its normal followed from bone to bone: off by less than 0.00002.
- `no_light_and_no_normal_leaves_the_range`: any bytes in a room's table and in the normals: the factor stays in 0..1, the tint in 0..1.75, so
  the largest colour, 145, stays below 256. VU1's own rounding: `tools/test_world_vsm.py`.
- `a_body_is_brighter_where_the_light_comes_from`: lit from the left, in 64 directions.
- `lights_that_cancel_leave_their_light`: between two lamps a ball has as much light as beside one.
- `pieces_have_the_light_of_their_points` (`people.rs`): what the EE cuts at the near plane is lit as what VU1 draws.
- People get more than the table says, by `BACK` and `BRIGHTER` in `glow.h`: the light of a room has none that walls throw back.
- `the_engine_finds_the_place`: with that, at each place what the file says, elsewhere nothing outside of what its places say.

**1.11 What lies on a surface.** Reducing may move a surface by a few pixels, and that is more than a sign is before its wall. `room::rest` finds what
is flat and lies at most 24 units before something, and brings it forward after the reduction until it is before all that has come to cover it:
by 1 unit in a room, outdoors by a step and a half of the console's depths (at distance d a step is d x d / 393,000), but at most halfway to what
stands before it. A flat thing placed right before another is made part of it. TESTED: `a_pane_stays_before_its_wall` and
`a_pane_that_is_a_thing_of_its_own_stays_too` (outdoors, at 6 distances and all roughnesses), `a_sign_in_a_hollow_is_seen_after_reducing` and four more
in `room/src/rest.rs`. *Not promised:* what is not flat, as a box or a frame, and what lies on the ground itself. Broken on purpose in 28 ways: 21 were noticed
at once, five more after tests were added, one was code that did nothing and is gone, one did not build.

**1.12 Light of a surface's own.** `convert::model::Own`: what is drawn without light is as its picture, in its colour; what is lit gets its own light added at the
corners. Where it shines only in parts, as a sign with tubes, that light goes into its picture, and what falls on it is made as much stronger: exact where as much
falls on it as expected (0.6 outdoors, the middle of what falls on such parts in a room), and cut off at twice that. What names something else for its light gets
that of a lamp or of a region's sun at 15:30 (`gamedata::HOUR`), as NVForever reads it. TESTED: `what_shines_does_so_in_the_dark`,
`what_has_its_light_from_elsewhere_is_dark_when_that_is`, `what_an_animation_makes_visible_is_not_there`. Broken on purpose in eleven ways, all noticed. *Not promised:* glows that fade towards their edges with the
way one looks at them, and what an animation does.
- `convert`, `people_get_the_light_of_the_room`: in the middle of a place what `Light::at` has there after gain and shoulder, for one lamp and light
  from all sides within 0.02. Of two lamps it cannot: one direction and one colour stand for both, 0.06 off on average, 0.5 at worst.
- Damaged tables: `accepted_files_are_read_within_their_bounds` for rooms, `an_index_with_any_numbers` for the land,
  `a_damaged_one_is_refused` for actors.

**1.13 Dither.** The frame has 5 bits a colour. A dot gets a number from -4 to 3 by its place in 4 x 4 before the rest is cut off, each number twice, so light of 3 of 255 brightens
three dots of eight by a whole step instead of none, in all three colours alike. TESTED: every whole picture that the laws draw (`law_draw`) must have switched it on and
written such a table before its first triangle. *Not promised:* light that lies in many layers is cut once for each, a little grain is seen near by.

## 2. No overflow
**2.1 `chain_build` writes at most `chain_words` words,** for every scene with counts up to MAX_PLACED,
MAX_THINGS, MAX_ACTORS and MAX_SPRITES, every list of quads, every room, every actor and every models file that passed its check. PROVED by counting, in words with the DMA tag:

| Written | Words | Times at most |
|---|---|---|
| `begin`: 15 registers | 4 + 8 + 4 * 15 = 72 | 1 |
| `constants` | 40 | 2, and one for each part and each actor; where things have clear panes, 65 more |
| `mode`: 3 registers | 24 | 4 |
| `use_texture`: 1 register | 16 | each change of texture |
| reference | 4 | each batch; 2 for one of an actor |
| cut batch | (4 + 9 + 6n + 3) rounded down to 4, at most 448 | 96 |
| sprites, n = 6 a sprite | 48, and 16 for a texture | each sprite |
| quads of the menus | 20 a run, 12 a quad | 128 runs, 1,500 quads (2.3) |
| FINISH | 16 | 1 |
| end | 4 | 1 |

- *Alignment.* Every tag starts on 16 bytes. All but a batch are multiples of 4 words; `close` pads a batch by at most 3.
- *Texture changes.* Batches that are not seen are left out. Taking an element out of a sequence never adds a change, so
  counting changes over all batches is enough, with one more at the start of each of the three runs of the room and of each part.
- *Cut batches.* `add` keeps nothing once 96 are written, so the last `flush` writes the 96th at most.
- *Sprites.* Several in a batch take fewer words than each alone.

- *Called parts.* A part wholly inside the safe planes takes its constants, at most one texture and one call (4 words)
  instead of a reference for each batch, so never more. What it calls is made by `runs_build` when a room is loaded, while
  nothing is drawn, and takes `runs_words`: counted a part at a time, because parts may share batches.

- *Actors.* Each member of the cast is drawn at most once a frame: a second time is left out, as is a number that the cast does not have.
  When called, one takes its constants and 4 words. What is called is made once (`cast_words`), as for parts.

TESTED: `chains_fit` asks for all of it at once, and gets **exactly** the words set aside when nothing is called. `accepted_actors_write_no_more_than_was_set_aside`
damages actors and draws the 664 of 1,500 that still pass.
Every test that draws does it twice, with parts called and with all listed: same triangles, same order, same textures. The scene's counts are
kept by `show.cpp` and `quad_add`: they stop at the limit, and there are FIGHTERS * LIMBS parts.

**2.2 The rest.** PROVED; what is constant is a `static_assert` in `chain.cpp`.
- *Packets.* Those of files: 18.4. One that is made for a picture takes 9 + 6n words and at most 3 of padding; 12 + 6n are set aside.
- *VU memory.* A batch from a file is 218 quadwords, one made for a picture 217, and the result is 217 from quadword 218 on. The buffers begin at 8 and 516,
  508 >= 435 apart, and end at 951 <= 1024. Constants are below 8.
- *Double buffering.* The VIF fills the input half of a buffer whose output the GIF may still read: these do not overlap. The
  program that writes that output again starts only after the program between them has ended, and that one's XGKICK waited for the
  transfer. Constants change after FLUSHE, and no transfer reads them.
- *Counts.* UNPACK 72 <= 255, addresses 145 <= 1023, GIF and DIRECT 770 registers <= 32,767. The programs have 988 pairs
  <= 2,048 (`test_world_vsm.py`); MPG takes 256 at a time, so they are sent in four.
- *Coordinates and depth.* 16 (2048 +- 2047) is in 16..65520; the depth's top is 65,506 <= 65,535. Below, the depth is
  DEPTH * 12 / z >= 0 and a rounding error becomes 0.
- *Colours.* 145 * 1.75 = 253.75 < 256. `model_check` refuses brighter files, `glow.cpp` limits the tint, and
  cutting stays between the two ends. Rooms have a tint of 1. On people there is a third factor from 0 to 1 (1.10).
- *Cutting.* A convex polygon gains at most one corner a plane: 8 corners, 18 vertices. If rounding made it slightly
  concave, a corner is dropped and never written outside.
- *Arrays.* Cells of the map: `nav_build` enlarges squares until there are at most 4,096, and each enters the queue once.
  Puffs: a ring of 96. Textures of a room, its things and its actors: `renderer_load` refuses more than 640 in all.

**2.3 Quads.** PROVED by counting. `quads_write` opens a run (20 words) only when a textured quad needs another texture than the run has, and never a
129th: the rest of the list is left out and counted. A quad takes 12 words, and the list ends at 1,500. Plain quads fit any run.
TESTED: `too_many_quads_are_left_out`, also with wild numbers; `chains_fit` reaches the bound exactly.

**2.4 No texture reaches into another or into a palette.** PROVED by counting. Each gets the blocks up to the last one it touches
(`gs_blocks`), and `graph_vram_allocate` gives each block once. Two textures may share a page, never a block. TESTED for every size there is
by `textures_do_not_reach_into_each_other`, against the order of the blocks as the GS manual draws it; the converter counts with the same numbers.

## 3. Movement
**Definitions.** The *band* at height z is from z + 34.05 to z + 124: above a step, below the head. A place is *clear* when every
solid's part in its band is at least 18 from the body's axis, seen from above. `player_move` works in steps
shorter than 9 units.

**3.1 A step that starts clear ends clear, on the ground and in the air.** PROVED: *clear* is what `push_out` found with nothing
left to push. A step ends in one of three states: `push_out` just said so for this very place; the height did not change
since it said so; or everything is put back to the start of the step, where the body then rests. By induction it holds for all
steps. The numeric meaning, "at least 18", is TESTED (Z) to 0.003 near the origin
and 0.02 at R = 32,000 and 87,000: `walking_keeps_clear_and_goes_through_nothing`.

**3.2 Such a step goes through no solid in its starting band.** PROVED (reals).
1. *Sideways.* Let s be the start, R = 18. All solids are at least R from s. The body is now r < 9 from s, and is pushed
   radially out to distance R from the nearest point q. For fixed r the new distance to s is greatest when s itself is at
   distance R from q; then the angle at q is at most asin(r / R), and the new distance at most 2 R sin(asin(r / R) / 2).
   With the margin of 0.01, four pushes give 9.33, 9.69, 10.11, 10.59. The body never leaves the disc of 10.6 around s,
   in which there is no solid.
2. *After a change of height* solids of the new band may push again, as far as 18.01 each time. The result is accepted only
   if it is nearer than 18 to where the body was, around which the old band is free; else the step is undone. This
   condition was missing; see "Counterexamples".

So a wall that fills both bands cannot be crossed. TESTED by the same test in random rooms, 419,000 steps; 0 failures.

**3.3 A fall does not pass a floor.** PROVED: the highest floor below old feet + 34.05 is found before moving down, at any
depth, and the new height is compared with it. A floor is a triangle with |normal z| > 0.5 under one of five points up
to 9 from the axis.

**3.4 Who has a floor below him always has one.** PROVED: a step sideways to where nothing at all is below is not taken, nor
one that is pushed there by a wall after a change of height. So nobody walks off the edge of the world, or falls out of a room
through a hole in its walls. TESTED: `nobody_leaves_a_closed_room` (rooms full of furniture with gaps too narrow for the body,
half of them without walls; 1.44 million steps) and `nobody_falls_through_a_steep_wall` (11,000 falls, at up to 2,500 units a
second). Each of the five conditions in the code was taken out once, and each time a test failed.

**3.5 Who has ground below is not put back.** Only who falls with no floor below, 1,000 units under where they began, is put back to the start.
TESTED: `a_deep_valley_is_not_the_end_of_the_world`.

**3.6 A jump.** The way down in a step is v t + g t² / 2, exact for a steady pull, so a jump of v = sqrt(2 g h) is h high whatever the rate, but for what
lies between two pictures. On the way up no floor ends it; on the way down a floor at most a step above the feet does, so it leads onto what is 61.6 + 34 high.
Who finds no room for the head falls from there. Height and pull are the game's, as NVForever measured them. TESTED: `a_jump_is_as_high_as_in_the_game`,
`a_jump_leaves_a_hollow` (30 to 100 deep), `a_head_does_not_go_through_a_ceiling`, `the_player_jumps`; and the walks of 3.1 and 3.2 and the falls jump now and then: of
270,000 steps in the air none goes through anything. Broken on purpose in six ways, all noticed; two of them only after the last two tests were written.

**3.7 Crouching.** The band of who crouches ends at z + 77, and 3.1 to 3.6 hold with it. Whoever would stand up is first tried at full height where they are:
if anything had to push them, they stay down. Who touches something already with the lower body is let up. TESTED: `crouching_keeps_clear_and_nobody_stands_up_into_anything`:
200,000 steps in random rooms, 8,000 of them under something too low to stand in, 6,300 times up and 455 times not, each held against the distance to the
solids. Broken on purpose: stands up without asking; a crouched body only 60 high. (One as high as the other did not compile when it was tried, so no test has judged it.) The eyes, at 66, are our choice: the notes give none.

**3.8 Nobody hangs in the air.** Who is not on the floor falls in every picture until they are, by the rules of 3.3; who is on it costs one comparison. Three
stay as they are: who sits or lies on something, who has no loaded ground (10.5), and who has no floor below at all (such places are used to keep somebody out of the way).
TESTED: `who_does_not_walk_falls_too`, at four lengths of a picture; `playcheck watch` asks it of every list (D10).

**3.9 Resting is not sticking.** 3.4 lets a body rest in the air over a gap too narrow for it, or before a place too low to stand on. It keeps the way sideways of that step,
where the body was clear at its old height; before, it was put back in all three directions, and since every step ended so, it stayed for ever. Not so on the ground: a
step up to where the head finds no room is not taken. TESTED: `who_rests_over_a_gap_walks_on`, `who_jumped_onto_too_low_a_place_walks_on`, `nobody_walks_into_a_step_too_low_to_stand_on`;
and 9.40 for whole places. Broken on purpose in five ways, of which one goes unnoticed: that it asks whether the body was clear matters only to who began inside something.

**Not promised**
- *Starting inside a solid:* at the start, a door's arrival, or after being put back. The body is pushed out by the nearest way, which may be the wrong side.
- *Narrow wedges.* If four pushes do not suffice, the step is undone. One stands still instead of sliding.
- *Who starts with nothing below* falls, and is put back at the start 1,000 units below it. Who has a floor below him never is, however deep it lies
  (`a_valley_far_below_the_start_is_not_a_fall_out_of_the_world`).
- *Thin triangles.* The floor test allows 0.05 square units, not units. A triangle with a side of length L counts 0.05 / L too
  far: 5 units for L = 0.01. The converter drops triangles below 0.0005 square units only.
- *Time.* dt is cut at 0.1 s, so a slower picture slows the player down. Nothing else depends on it.

*Depends on:* each triangle is listed in all cells its bounds touch (ASSUMED for a file, tested for our writer), and normals have length one.

## 4. Pathfinding
**4.1 A link was walked from the centre of one of its squares to within 2 units of the other's.** PROVED: `nav_build` sets
links only then. It sets both directions. Drops do not break that: the walker has to be on the ground after every
0.09 s, and in that time it falls at most 7.6 units, so no drop of more than 34.05 becomes a link, and lower ones can be climbed. Yet it is
not exact: in random rooms 109 of 582,202 links could not be walked in one direction (`ways_are_shortest_and_lead_nearer`).

**4.2** PROVED, over the squares and their links:
- Breadth-first search gives the least number of links; at most 4,095, so 0xffff is free for "no way".
- `nav_way` aims at a square with a smaller distance: some neighbour has d - 1. A diagonal is taken only with
  both ways around it open.
- *Walking straight in that direction, the first new square is nearer to the goal.* To a neighbour, the line stays
  in the two squares. For a diagonal c, the grid is two-coloured, so d(c) = d - 2, and the two squares beside
  it, linked to c, have at most d - 1. TESTED by the same test.

So for a goal that stands still the distance falls until it is 0, *if the body gets where it aims*.

**4.3 It does get there** is only TESTED: in the demo, from every square to 12 goals, 3,264 walks, all arrive
(`who_follows_the_ways_arrives`).

**Known gaps.** One floor only: a figure above or below a square is taken for one on it. Links were walked from centres, not
from everywhere in a square; diagonals were never walked. From an unknown square the nearest known one is aimed at, even through a
wall. A goal without a known square nearby leaves the old distances in place.

### Walking maps
`runtime/core/ways.h`, with the game's own maps or ours (`format/ways.md`). Used by all people and the player of code; the squares above are left to the
fight. Tests are in `corecheck/tests/ways.rs`, over random fields with holes, steps and walls, if nothing else is said.

**4.4 From every triangle of the goal's area the table leads to the goal, at the latest T / 96 + 1 steps after its search began,** T the triangles
of the area. PROVED: a triangle's edge is written when it is settled, and leads to one settled before it, so following it ends, and only the goal
has none. Each step settles 96 or ends the search. Neighbours know each other (checked), so the search from the goal reaches whoever can reach the goal.
TESTED: `a_search_ends_and_every_answer_leads_to_the_goal`, 19,047 triangles. While others wait too, one search after the other is done, the oldest
wish first; until then the way to a goal within 600 units serves, or one stands still. *Not shortest:* the length is measured from middle to middle of edges.
With large triangles it was up to 1.56 times that along the squares.

**4.5 `ways_step` settles at most 96 triangles, and none when nobody waits.** PROVED: the loop. A walker looks at up to 32 edges ahead and at
4 triangles around his own. When he has left them, or wants to go elsewhere, the squares around the place are searched: as many as lie within 400 units,
which the map's writer bounds, not the engine. TESTED: 12 walkers, four of them with goals that change in every step, on 1,588 triangles: at most 797 in a step.

**4.6 Who takes steps of up to 9 units where `ways_to` says arrives.** TESTED: `who_goes_where_he_is_told_arrives`, 1,294 walks with walls around the map.
21 units from the rim are asked for, a body has 18; in passages 36 wide 3 % of the steps were nearer than 5. `everybody_gets_everywhere` and
`playcheck trips` say the same of whole rooms with their solids. Not promised: that a map drawn by hand leaves room between two solids. In one
room of the opening a stool stands 24 units from a counter, and the map leads through.

**4.7** The number counts the maps opened since the start of the program, not since that of the game: the player of code outlives a game that is loaded. TESTED:
`no_map_has_the_number_of_an_earlier_one` in `playcheck/tests/saving.rs`; all lists with a save every 60 pictures.

Broken on purpose, and a test failed each time: a search without bound; the wrong edge written; neighbours, corners, list, order and points not checked; the next edge
looked for on the wrong side; the way that serves until then followed to its end; no distance from one side; the height ignored; straight on after a
push; an old goal kept; too little memory; a search for nobody; doors that stay shut or open. *No test sees* when the newest wish is served first instead of the oldest.

## 5. Rays
**`ray_room` finds the nearest hit within `reach`.** PROVED (reals). A hit at distance t lies in some cell, and its triangle is
listed there, as its bounds touch the cell. The walk visits the cells of the ray in order. It stops when the best hit is
no farther than the next border, so any later cell holds only farther points; or at the end of the ray or of the grid, beyond
which are no triangles. It ends after at most across + down cells, and never leaves the grid: PROVED.

*Rounding.* The next border is a running sum. After k cells it is wrong by (k + 2) u t: 0.08 units for 96 cells and 7,000
units. A hit may be reported that much too far, and a triangle missed that lies wholly within that distance of a cell's corner. Rays within 1e-6
of a grid direction count as parallel to it and drift by 0.005 in 5,000 units. TESTED (Z): `rays_miss_nothing`, 40,434 hits in
rooms up to 12,000 units, R up to 50,000: none missed, at most 0.04 too far.

**Not promised:** triangles seen edge-on or tiny (determinant below 1e-6, that is twice the area seen along the ray).

### The camera behind the player
**5.1 Everywhere on the way that `ball_room` or `ball_box` calls free, nothing solid is nearer than `radius`.** PROVED (reals). Who is F away from the
nearest point of something can go F - radius in any direction and is still radius away; `roll` goes no farther in a step. It ends after 32 steps and
is then too short, never too long. A triangle is skipped only if it lies outside the box around the whole way, or if both ends of the way are on one side
of its plane and farther from it than the ball reaches. The cells looked at are all that this box touches. `BALL_NEAR` = 9 is more than the 8.32 to
a corner of the near plane. TESTED: `a_ball_goes_through_nothing`, 24,000 ways, half of them 86,000 units from the origin, each with both roundings: at most 0.006
too near; 1 in 100 stops more than 0.2 early. `a_ball_goes_through_no_box`: 60,000 ways.

**5.2 The camera's ball touches nothing solid: walls, doors, and other things that hold the player up.** It rolls from the player's head to its place in every
picture, after everything else has moved, so it comes in at once; it goes out again at 110 units a second at most. Where it cannot even begin, the
camera is in the head, which 3.1 keeps clear. TESTED: `the_camera_behind_goes_through_nothing`, 36 players who press anything, 105,000 pictures;
`the_camera_stays_out_under_a_low_roof_after_a_step_down`. The same test plays half of them a second time without the view: they come to the same place and the
same story. *Not promised:* people do not push the camera, nor does what is seen but not solid, so it can stand in those.

**5.3** TESTED by the same players: `look_for` measures the angle from the camera and the reach from the head. When the story moves the player or the view
after that, nothing is named in that picture.

Broken on purpose, and a test failed each time: a ball a fifth too small; one edge of each triangle left out; triangles skipped too eagerly; a ball smaller
than the near plane; walls, then things, not in the way; out at once; a head too high after a step down; a ball that begins at the ceiling it touches; a body that does
not turn; reach measured from the camera; the name kept when the story moved the player; the view lost at a door.

## 6. Files
**After `room_check`, `model_check` or `ways_check` succeeds, nothing reads outside the file or writes outside what was set aside.** PROVED:
- *Tables.* Every offset + count * size is computed in 64 bits and compared with the file's size.
- *Numbers in tables* that are used as an index are compared with the length of what they index: textures and packets of
  batches, batches of parts, starts of cells (in order, so none exceeds the last), triangles of cells, visible sets.
- *Numbers computed from floats* are limited after or during conversion: `cell_at`, `ray_room`, `glow_at`, `nav_cell`, `seen_from`. A NaN, which
  only the PC has, ends up in the first cell or outside.
- *Writes:* 2.1, 2.2; `seen_from` stops at both ends.

TESTED: `accepted_files_are_read_within_their_bounds` damages files, puts them against memory that must not be touched, and walks,
looks, fights and draws in the 737 rooms and 768 models that still pass. `lib.rs` has the older `damaged_rooms_are_refused`.

**Not checked, and so ASSUMED:** batch boxes hold their corners, a part's reach its corners, every triangle is listed in all its cells. Breaking these
gives holes or walls that do not hold, never a bad access.

## 7. The fight
All PROVED by the control flow, and TESTED (Z) in 16 fights of 6,000 steps: `fights_stay_within_their_bounds_and_go_on`.
- *Health* is in [0, 100]. It only falls in `step_pellets`, which sets it to 0 when it would pass it, and only rises through
  `fminf(100, ..)`. It is 0 exactly while beaten. A standing figure has more than 0: at 0 or less it breaks at once.
- *Rounds* are in [0, 8]: a shot needs one, and loading sets 8.
- *Puffs* are at most 96, *pellets* at most 24: a ring that overwrites the oldest, and an array that takes no more when full.
- *At most two aim.* Figures think one after another, and only `think` starts to aim, after counting those who do.
- *There is always a next wave.* Beaten: `down` grows each step, and beyond 3 s the fight starts again. Cleared: when no figure stands,
  none can start to before a new wave, so `between` grows and passes 5.5 s, unless the player is beaten first, by a pellet still
  in the air; then the first case applies. Pieces cannot delay it.
- *No promise:* that a wave is ever cleared. A figure that cannot reach the player or be hit stays (see 4.3).

*Depends on:* time goes on (dt > 0).

## 8. Speech
`stream.cpp` and `reads.cpp`; tests in `converter/crates/corecheck/tests/stream.rs`, where a disc and an SPU2 made of code stand on
both sides. That SPU2 follows the marks in its memory, which is full of wrong ones at the start, and keeps every block it plays.

**Definitions.** Sound is read in *pieces* of S = 32 KiB into the *stage*, goes from there in N = 8 *parts* of C = 4 KiB, one with each order,
into a *ring* of R = 32 KiB, in which the voice goes round. B = rate * 16 / 28 are the bytes it plays in a second. *p* is the longest time
from one order to the next. *sent* and *heard* count the bytes given to the ring and played. A read takes the time from
the moment it is asked for until the drive has finished, waiting for its turn included. The *guard* is G = 0.2 s.

**8.1 If every read ends within T = S / B - (N + 1) p - G, the voice is never held and plays every block of the line once and in order.** PROVED (reals).
*Claim:* when a read is asked for, the voice needs the first byte of that piece not before S / B - (N - 1) p later.
1. *The second piece.* The voice starts with the order that carries the first part. N - 1 orders later, (N - 1) p at most, the stage is empty and the
   second piece is asked for: the ring has room for a whole piece, R >= S. The voice needs it S / B after its start.
2. *It comes in time.* The read has ended after T, the next order after that is at most p later, and that order is carried out before
   the one after it, p later: the first part is there after T + 2 p = S / B - (N - 1) p - G. That is G before it is needed, so no order holds
   the voice. The other parts follow p apart and are needed C / B apart, which is longer.
3. *The next one.* If the ring has room for each part, the stage is empty again at most T + N p after the read was asked for, and the
   next piece is needed S / B later than this one: S / B - (N - 1) p + S / B - T - N p > S / B - (N - 1) p from now. If a part had to wait
   for room, look at the last one that had to: with it the ring holds at least R - 2 p B. The k parts behind it go p apart and last C / B each, so when the
   stage is empty the voice has R / B - 2 p + k (C / B - p) left, and that is more than S / B - (N - 1) p. Either way the claim holds again.

| Samples a second | S / B | T with an order every 1/30 s | with one every 0.13 s |
|---|---|---|---|
| 16,000 | 3.58 s | 3.08 s | 2.21 s |
| 22,050 | 2.60 s | 2.10 s | 1.23 s |

TESTED: `a_line_is_heard_whole_when_every_read_ends_in_time`, 384 lines, a quarter of them with every read as slow as T and every order as late as p;
`the_time_allowed_is_not_far_from_the_time_that_is_needed`: the voice is first held when reads take 0.09 to 0.12 s longer than T.
*A line ends exactly at its last sample:* the last block carries the mark that ends it and no other does, since `stream_order`
sets every mark. What the last block has left over is silent. The game knows it at most four orders later.

**8.2 The voice plays nothing but the line.** PROVED, if an order comes at least every G.
- *Nothing is overwritten that is still to be heard.* A part goes to [sent, sent + C) only if sent + C <= heard + R, and `heard` is never ahead of
  the voice.
- *Nothing old is heard.* An order that leaves less than G of sound ahead sets the pitch to 0 and the voice stands still, in the middle of a
  sample if need be, and goes on from there when the part has come.
- *A line that is stopped or replaced* while its piece is on the way: the read still ends in the stage, but it is marked `stale`, and nobody reads the
  stage or asks for more before it has ended. An order for the new line does not start the voice before one has stopped it.

TESTED: `a_late_read_makes_a_pause_and_never_a_wrong_sound` (reads of up to 4 s, one in five fails), `stopped_and_replaced_at_any_moment`
(1,400 lines, reads under way 2,500 times, orders that the driver does not take), `damaged_files_do_no_harm`.
*Without orders for longer than G* old sound can be heard, but only when a read is late too. After 3.6 s without orders the line is given up
(`lost`). Once a room has been read, the engine makes no order for 0.14 s; that was measured in PCSX2 and is why G is not 0.1.

**8.3 Speech waits for one piece at most.** PROVED: `reads_next` asks in the order of the numbers and speech has the lowest. A file is read
64 sectors at a time. So a read of speech ends within p + two seeks + 81 sectors: with 0.1 s for a seek and the 2.2 MB/s of
a DVD's innermost track 0.31 s, far below T. TESTED: `a_room_is_read_beside_the_speech`; a line begins within 0.27 s there.

**8.4 A line asks the disc once for each 32 KiB of its sound.** TESTED: `a_line_asks_the_disc_once_for_each_32_kib_of_sound`. At 22,050 samples a second that is every 2.6 s.
Each of these reads takes the head away from the land (57.9) and back, two ways of 160 ms on a slow drive for a read of 16 ms. With pieces of 16 KiB it was every 1.3 s, a quarter of such a
drive's time.

Broken on purpose, and a test failed each time: a part written one part too early; the voice never held; a stale read taken for the new
line; no mark at the end of the ring; none at the end of the line; start and stop in one order; the answer to the starting order believed;
files before speech.

*Depends on:* the drive's speed (ASSUMED; no console has run this); a voice with pitch 0 keeps its place (PCSX2 does; ASSUMED for the console); one stream. Two
would share the part in each order, and p counts double.

## 9. Menus
The pages over the picture (`runtime/play/menu.h`). Tests are in `converter/crates/playcheck/tests/menus/main.rs`: `cargo test --release -p playcheck
--test menus`. `random_presses` plays 160,000 frames from eight seeds, with scripts, menus, talk, blows and presses at random. Nothing here
is proved.

**9.1 Every page that the story opens can be left.** From any state that `random_presses` reaches, a fixed row of presses for that page leads away from
it. A box all of whose buttons are impossible, or one without any, is left with CROSS; the script hears -1 or 0. Talk is left by its answers; that a
story always offers one that ends is the story's matter.
Since 39.4 CIRCLE takes such an answer where the talk has one that only ends it, and says so where it has none.

**9.2 What comes out is valid.** The attributes are from 1 to 10 and have the sum asked for, if seven attributes can have it (7 to 70), else the sum of the
player's own and the setting; as many skills are marked as were asked for (1 to 4, else the setting), or all if there are fewer; at most as many traits
as the setting says; a name has 1 to 20 letters, not only spaces. The exact sum is tested in `attributes_must_add_up`; `random_presses` sees only that
it is not too small.

**9.3 No press does anything on two pages.** A page that has just come gets none of that frame's buttons, and a direction still held counts only when it is
pressed anew (including when `asks()` opens or closes a question in `menu_make.cpp`: `held_direction`). In a frame in which a page was open before or after the step, `menus_step` says so, and the caller gives the buttons to nobody else.

**9.4 Nothing is written outside.** Texts of 6,000 letters, letters 2 dots wide, 700 kinds of things in a chest, and stories with one to four damaged bytes
(1,600 of 3,000 are taken by `check`). `Menus` lies between guards that must stay whole. The list of quads keeps room for the ellipsis and the frame.
All of it ran once with LLVM's AddressSanitizer, which found nothing in the engine. That is not part of the usual tests.

**9.6 No panel lies over letters** that were drawn before it, and no letter over another, if both are of one picture: what somebody says in passing leaves the name of what is looked at
its place right below the cross, and notes theirs. The newest line is always there, another one where there is room.

**9.16 to 9.21, the look** (`docs/interface.md`, I5 to I10). `within` in the tests holds 9.16 and 9.19 against every picture that any of them draws: on Kilnlight's story, by chance too, and
with `a_story_from_outside` on every page of a converted one. 9.17 is `legible` in `roomtool::style`: a style that breaks it is not written. A letter has a dark edge
of 0.92, and that is what it is measured against while walking; on a page also against the page's own colour; both over white and over black. For 9.18 the picture is painted over a room, and a dot counts
as covered if it differs by more than 34 of 255. 9.19: `corecheck`'s model of the console refuses a picture sent anywhere but to its own page, of another size, late or not at all. For 9.20 the lists of errands of
Kilnlight and of the opening end with the same digest whichever style is on the disc.

Broken on purpose in 14 ways: a line one high; words too near to the edge; a colour too dark; a plate behind what is said in passing; full health that stays; a picture not sent, or sent to
another page; drawing that moves a cursor; the sign of a cure for a scratch, of a weapon never, of a reload without rounds; in the file a picture that is not there, the title's pictures off their
place, a colour that covers more than all. Five were not noticed at first: the title was only looked at and not measured, a scratch, the weapon's sign, the number of a picture, the title's place. Now each is.
*Not promised:* that the title has its pictures. The room behind it must leave 146 KiB of the graphics memory; the first one of the opening leaves 222.

**9.5 Lines are broken once.** `Menus::breaks` counts; it stands still while a page is looked at and its cursor moves. What does not fit ends in an ellipsis
or can be scrolled.

**9.30 to 9.32, talk.** `talking.rs`: the letters of the last picture in which something was said are looked for, one after the other, in each picture with answers. Of a response longer
than three lines its last part stays, as it was last seen. Six rows in all are shared by the words (at most three) and the answers, which scroll. Who only presses CROSS gives each answer once and is out of
the talk in the end; an attempt that failed can be made again (it is not dark) but the cursor does not begin there. `cross_alone_says_goodbye`. `a_goodbye_is_a_goodbye` in `playing.rs`; others can be spoken to at once (9.10).

**9.33** `one_looks_at_oneself_from_all_sides` and the test of 9.15. `Scene::bare` clears the picture to the dark of the pages in place of the room's own colour.

**9.34** `head_and_body_have_one_skin` in `actor/tests/player.rs`, by hand, as it needs the game. The colours of a skin are those of a race and of a person added up. The player's record holds one man of one
race; his numbers with another race's came to a sum below black for 0000424A. So each look is now one of the ten faces that the game itself offers for that race and sex (chosen by eye) (`story::player`).

**9.35 to 9.38** `truth.rs`; 9.37 also in `within`, for every picture that a test draws. In a trade the price is the only number of money for a thing. Rounds weigh something only in the harder way, as in NVForever.

**9.10 A page that has just come is not pressed yet.** `menus_step` takes CROSS and START away until `menus_hears`: `HEARS` after the page, after the answers
of a talk and after a question, and once both were up. In the world, too, CROSS uses nothing and START opens nothing so long after a page has gone, or who
hurries through a talk begins it again. Directions, CIRCLE and the rest count at once, but for the CIRCLE after the question of 9.11. `making.rs`:
`a_hurried_press_does_nothing_to_the_page_that_comes` for each kind of page, `answers_and_the_next_page_wait_too`. `tools/hurry.errands` plays the whole opening so.

**9.11 What comes only once is asked about.** Name, looks, attributes, marked skills, traits: `start_asks_before_it_keeps`. Spending the points of a level and
choosing a perk are left with CIRCLE and wait, so they do not ask.

**9.12** `circle_puts_back_what_was_there`: the label says "start over". On all five pages that come only once, after 0 to 11 odd presses (200 rounds per page), CIRCLE alone loses nothing; when nothing was changed since the page came it does not ask and nothing happens; when something was changed it asks first with "No" chosen, "Yes" puts back what was there when the page came, and "No" or CIRCLE at the question leaves every choice as it is. "later" on the page of a new level stays as it is.

**9.13** `a_refusal_says_the_next_step` has the words of each; `forty_odd_presses_make_no_odd_character` (3,600 rows of 40 presses) meets no refusal without words,
finds the way on afterwards by what the page says, and what comes out is a character (9.2).

**9.14** `to_look_different_moves_nothing` in `playcheck/tests/playing.rs`. The body is made anew by whoever draws it, when it sees that people or sex are others.

**9.15** The same test: on every picture of the page the body is in the free part, whole, faces who looks, and is the one that is chosen, before it is kept. The
eye is 30,000 above the place, so nothing of the place is in the picture. The engine reads a body only when the choice has stood for 8 pictures; a change
took 197 ms in PCSX2, with nothing late afterwards. A disc without a body for that look shows the room beside the list. *Not promised:* the time on a console.

**9.40 No place without a way back.** `playcheck traps <folder> [room] [reach] [shift]` lets the engine's own `player_move` and `player_jump` find the places where one can stand, from
the doors on, all doors open: on foot in eight directions for 0.55 s, and with a jump where the way is blocked. Of each cell of 50 units the first place found is gone on from. A cell from
which no way back to a door was found is then tried 144 times by chance. So what it calls a way is one; what it calls a trap may still have a way out, and since a cell has more places than
the one that was tried, `shift` moves the grid. On the disc of the 25th: 0 of about 7,000 places in 11 rooms, with four grids; 1 of about 198,000 within 13,000 units of the town, the
same one with three of four grids; 1 more up to 20,000 (`docs/bugs.md`). `a_pit_without_a_way_out_is_found`: a pit 140 deep in the yard is found with the way into it, one 80 deep is none.

**9.41 Whoever strays can go on.** `playcheck strays <folder> <list>` begins at moments all along a list of errands. A hand led by chance walks, jumps, touches, talks and presses in every
page for a minute, or shoots as well; then the player of code goes on with the list. Broken laws, a page nobody gets out of in 400 s, and a message that stops the game are faults. That
the list does not come to its end is none by itself: who declines an offer or eats the plant they were sent for has another story, as in the original, and an errand may stand in a bad place to
shoot from. On the disc of the 25th, before anything was corrected: 599 of 600 games through the opening came to the end, and of 360 through the lesson and the fight on both sides 41 of 60. It found
the save that could not be loaded (10.11), and who was left behind (10.12); each of the other ends was looked at. `who_strays_finds_no_page_without_a_way_out`: 60 games of Kilnlight, 53 to
the end. Broken on purpose: crafting, the trade and the notes cannot be left; noticed each time.

**9.46 Acting notes are stripped.** `shown_text` in `converter/crates/gamedata/src/story/make.rs` follows NVForever's rule (`dialogue.rs:296-315`) through `topic_name`, `response_text` and `line_prompt`:
it drops stray `}`, drops from `{` through the first `}` (else the first `)`, else the end), keeps `[...]`, and collapses whitespace. `STORY.DAT` stays at version 16.
TESTED: `acting_notes_in_curly_brackets_are_not_shown`, `dialogue_texts_in_story_file_have_no_acting_notes`, `no_note`.

**9.47 Partial traits and own traits.** `use_here` in `runtime/play/menu_words.cpp` names which effects and points work for `Story::Use::PART` instead of one fixed sentence, and `draw_me` in
`runtime/play/menu_book.cpp` lists owned `PERK_TRAIT` entries along the footer line `UNDER` under "Traits" (fitting 23-letter traits whole). TESTED: `a_partial_trait_names_what_works`, `the_you_page_names_chosen_traits`, `long_trait`.

**9.48 Talk and trade without colour alone.** `draw_talk` in `runtime/play/menu_draw.cpp` separates the speaker's last line from the answers with a 12 px gap, a divider rule, a vertical bar, a 14 px
answer indent relative to the spoken line (`WORDS_LEFT = 48` to `62`) and a cursor marker. `draw_trade` in `runtime/play/menu_trade.cpp` always draws the 7x7 square for worn items and adds a separate 6x8 directional arrow for items chosen for trade.
TESTED: `question_and_answers_are_told_apart`, `worn_and_chosen_have_different_shapes_in_trade`.

**9.49 Note truncation, singular XP and Done ordering.** `Pen::write` in `runtime/play/menu_draw.cpp` backtracks to a space or hyphen before truncating with an ellipsis (unless one word, with optional leading spaces, fills the
line) and trims trailing spaces and colons. `draw_note` writes "experience point" for 1 and "experience points" otherwise. In `runtime/play/menu.cpp`, `note_rank` places `NOTE_GOAL_DONE`,
`NOTE_TASK_DONE` and `NOTE_TASK_FAILED` at rank 1 above hints, messages and pickups; `note()` drops superseded task/goal notes before checking `MENU_NOTES` overflow, and lets rank <= 1 break in while
only calling `notes_leave` when what is shown has stood past 1.5 s (so items, papers, XP sums and notes from talk are kept). When a script ends a goal and opens the next in the same moment, "Next" still stands 5 s before "Done" (law 9.27).
TESTED: `tasks_are_not_cut_in_the_middle_of_a_word`, `one_experience_point_is_singular`, `done_is_not_shown_late_after_next_or_messages`, `kept_when_done`, `kept_in_a_talk`, `sum_of_experience`, `done_after_a_press`.

**9.50 Speaking in passing and the Talk label.** `speaking_aim` in `runtime/play/menu_draw.cpp` hides the "Talk" label while the aimed person has a non-empty passing line (returning it when the line ends
and leaving `CROSS` unchanged), `reload_shown` tells `draw_passing` when a Reload prompt occupies `LABEL`, and `draw_passing` checks `LABEL..LABEL+LABEL_HIGH` for either speaker (defensive for the first speaker at current constants, where `AROUND - 1 - 3 * TEXT_ROW = 284 >= 282`). TESTED: `no_talk_label_over_somebody_who_is_speaking`,
`cross_still_talks_while_speaking` (`playing.rs`), `passing_speech_does_not_overlap_label`.

**9.22** `what_is_used_makes_no_note`: eating makes none, taking away does. The same for what is thrown (`holding_longer_throws_farther`) and for a pin that breaks (`a_lock_is_picked_or_not`). It failed before the use said that it is one.

**9.23 The mark leads there.** Shortest is the way through the fewest doors, then the one with the fewest steps in straight lines; a door that the player cannot open
is taken only when there is no way without one, and one that is not there or destroyed never. `first_door` in `runtime/play/signs.cpp` looks at all doors of the disc.
`the_mark_leads_to_the_first_door_of_the_way` compares it with Floyd and Warshall's way of finding all shortest ways, which shares no line with it, and every mark with
that. `a_way_that_is_shut_is_none`: locks, doors destroyed and switched off. `playcheck signs <folder>` does the same on a player's files: every goal of every quest, from
the place of every thing and from a net over the land, and that who goes through the marked door is nearer afterwards. That one can walk to that door is not said.

**9.24 One mark counts.** Followed is what the player chose in the book or a script made the active task, as long as something of it is to be done, else the first task that
has something. The next thing to do is the nearest target of the last goal that is open, as what may be done besides stands before it in the original's lists; the rest of
the task is marked as besides. `one_task_is_marked_and_one_mark_counts`.

**9.25 One sign on the compass.** `one_sign_on_the_compass_counts` turns once around in quarters of a degree. Inside the strip the sign lies over its place to 1.5 pixels, five times as
large as any other and brighter; outside it has another look and stands at the end of the side to turn to. The strip is drawn in steps of 4 texels that fade over the
last 24 at each end; its pieces join without a gap. While a note about a task or a hint of the story is up, the sign flashes, as the original's own hint promises.

**9.26 What is under the cross.** `look_for` in `runtime/play/look.cpp` follows the look to the boxes of things (`Placed::shape`, right to a fourteenth of their size, `a_shape_keeps_the_box`;
a door within a room has the box of its model where it stands now). What the look goes through, or passes by less than 3 units and 4% of the distance, counts; the smallest wins, as it lies on or before
the others. If there is nothing, what stands close below the look is meant: at most 120 away and 80 lower, no small things. The way to that point must be free.
`what_is_under_the_cross_is_named` walks along each look in half units instead. `playcheck looks <folder> <errands.txt>` counts the same on a player's disc. Who fights the player, or would, is
offered nothing, not even by name, as in NVForever (`activate.rs`, `Action::Hostile`): `who_fights_the_player_is_offered_nothing`.

**9.27 Notes.** `what_to_do_next_is_said_first`: with 0, 3 and 40 things picked up just before. Only the last goal that is open is the next one, as in 9.24; of several
that come in one moment only that one is told, and the book has the others. An answer to a press (a lock, no
book) breaks in like it, and a goal or task done (`rank == 1`) does too; whatever stood under 1.5 s stays in the queue and comes again (`kept_when_done`, `kept_in_a_talk`, `sum_of_experience`, `done_after_a_press`). Some scripts give the same hint again and again: it rests for a minute, `a_hint_rests_before_it_comes_again`.

**9.28 What is followed stays.** A new task is followed at once only when none is followed that still runs. `what_is_followed_stays_followed`. Without it the first note of the doctor's
goodbye and the mark after it were those of the longest search of the game, and not of the next step.

**9.42 Stopped open quests stay followed.** A quest stopped by `StopQuest` (`flags == 0`, neither `COMPLETED` nor `FAILED`) that still has a displayed undone goal stays followable in `followed()` and `follow()`, matching the book (`menu_book.cpp:75`) and NVForever (`quest_targets.rs:42`, `game.rs:5216`). In `followed()`'s fallback scan, running quests come before stopped ones; in `follow()`, a stopped quest with no open displayed goals yields `active_quest`. Without it, trigger `0011E660` stopping `0010A214` on exit from `00103DF9` sent the compass to `000842DD` (`001073E8`) instead of `00104E85` behind `0010636F`. `a_stopped_open_quest_stays_followed`, `a_new_task_takes_over_from_a_stopped_one_with_nothing_left`, `one_that_runs_goes_before_one_that_was_stopped`, and `playcheck signs <folder>` stops each open quest alongside another running quest to check it.

**9.43 Targetless `ON_HIT`/`ON_HIT_WITH` goals.** When a displayed goal has `targets == 0`, `marks_find` caches once (when the goal changes, in `Game::hit_forms`/`hit_vars`) up to `HIT_TARGETS` placed objects whose `ON_HIT` or `ON_HIT_WITH` script calls `SetObjectiveCompleted(quest, goal.number, 1)`, using the single `play::hits_goal` declared in `runtime/play/play.h`, and skips each object when hidden, `GONE`, or once the script's own variable tested against `0` becomes non-zero. On the opening disc this marks `0010A202`–`0010A205`, `0010A207`–`0010A209` during `0010A214` goal `10` with no hardcoded form IDs. Verified by `targetless_on_hit_goal_marks_remaining_targets`, `playcheck signs <folder>` (independent 7-object oracle with `00168A92` enabled), and `playcheck signs <folder> tools/lesson.errands` (`7 -> 6 -> 5`).

**9.44 Holstered weapon choice feedback.** `weapon_step` publishes `g.hud.rounds` (and `g.hud.spare` when drawn or `a.loaded > 0`) for ammo and thrown weapons even while holstered (`!a.out`), so changing weapons with d-pad left/right shows the chosen weapon's count immediately and `R1` draws that choice. Suppressing `g.hud.spare` when `!a.out && a.loaded == 0` keeps `menu_draw.cpp:636` from drawing a false `[SQUARE] Reload` prompt while holstered. Showing a weapon name or melee weapon choice while holstered requires `menu_draw.cpp` (outside Package A). `holstered_weapon_choice_updates_hud_and_draws_on_r1`.

**9.51 Talk camera framing.** `talk_camera` runs in `play_show()` after `menus_draw()` and adjusts only `out.camera`, never `g.me`. When another active non-lying walker blocks `eye -> face`, it tries lateral camera offsets (then shorter steps forward) that keep `free_way` clear to both `orig_eye` and `face`. When a full-width talk plate (`q.x == 0 && q.y > 0 && q.width == UI_WIDTH && q.height > 2 && q.height < UI_HEIGHT`) is drawn, it pitches `out.camera` so the speaker's face projects into the upper band above the plate (`target_y` in `[60, min(180, top - 45)]`). `talk_camera_keeps_speaker_face_clear_of_panel_and_others` in `playcheck/tests/bodies.rs`.

**9.52 Behind camera and people.** `behind_camera` in `play_show()` (`runtime/play/play.cpp`) leaves `runtime/play/behind.cpp` and `g.behind.eye` untouched (keeping law 5.2 and all errands digests exact). When an active non-lying walker intersects the forward sight ray `[0, min(104, dot(head - eye, v.ahead))]` expanded by `BALL_NEAR`, `out.camera.eye` slides forward along `v.ahead` past that walker, clamped against `ball_room` and `g.solids` so the camera never enters geometry and the middle of the picture stays on the exact shot line. In `people_show()`, when `g.behind.on && !behind_front(g)`, any walker whose vertical segment is nearer than `20.0` units to the drawn `out.camera.eye` is omitted from `Scene::actors` (and therefore its held weapon is omitted by `minds_show()` too), leaving first-person views and digests unchanged. `behind_camera_pulls_in_for_person_in_the_way` and `near_camera_person_hidden_in_behind_view` in `playcheck/tests/bodies.rs`.

**9.53 Muzzle flash clearance.** In `runtime/play/weapon.cpp`, first-person muzzle flashes use `size` `4.5` (pistol) / `5.5` (rifle), `alpha` `0.75`, and `down` offset keeping the flash top below the crosshair while aiming; third-person player flashes use `size` `5.5`, `alpha` `0.85`. In `runtime/play/minds.cpp`, NPC muzzle flashes use `size` `4.5` (<= `5.6` with random jitter). `runtime/ee/show.cpp` (standalone Kilnlight combat demo) uses `size` `6.0`, `alpha` `0.85`. `muzzle_flash_keeps_target_visible_while_shooting` in `playcheck/tests/bodies.rs`.

**9.60 to 9.64 The player's arms.** They lie behind the body in `MEnn.DAT` (`format/actor.md`) and hang on the weapon that is shown (`runtime/play/hands.cpp`): guns
lie on the line of sight as before and the arms follow (`hands_show`); blades, fists and what is thrown are held as the game holds them (`hands_carry`). While a shot
kicks, a gun in the sights stays 2.6 units lower, as two rifles had a thumb on the cross. The arms take the place in the scene of the player's body, which the eyes
never see, so they need no memory of their own for points; triangles behind the eye are cut, as with a weapon. The loading page draws no scene. With the option `HANDS` of the
converter's `opening` off, files and pictures are as before. All 16 lists of errands, from the eyes and from behind, came to the digests of the engine and the files without arms.

**9.29 Doors.** `a_door_says_where_it_leads_or_what_it_lacks`, `a_door_that_must_wait_says_so` (a script holds it shut until the story has come so far), `no_book_yet_is_said`. Places outdoors have no names in the original: there it says that one goes outside.

Broken on purpose (`tools/breaks.py`), and a test failed each time, for 9.10 to 9.15: no waiting; a button counts that was never up; answers count at once;
START alone keeps; START answers the question; the way back from the question loses the choice; CIRCLE puts nothing back; a refusal gone after 1.6 s; another
reason told; the player put on their feet by new looks; the room instead of the body; the body not as chosen; from behind; behind the list.

Broken on purpose, and a test failed each time: done with points left; too few skills; a trait too many; an empty name; skills that are never done; a box that
stays; attributes asked for again and again; the press that opened a page used on it; a held direction carried over; answers at once; closing a page not
told to the caller; no room kept in the list of quads; no ellipsis; width ignored; both lists and the name written beyond their ends; lines broken in every
frame, answers too; what finds no place in a bag lost. Two of them no test saw at first: the room in the list of quads and the end of the
list of things. `more_than_a_list_holds` and the letters 2 dots wide are there for them.

*Depends on:* `check` (6): the menus read what it has let through. A test must run only code that a table names, or `check` has never seen it.

## 10. The land in pieces
`runtime/core/land.cpp`; tests in `land.rs`. A piece has all solids within `reach` of its square. While another one is read, people walk
on in the one that is drawn, also outside of its square.

**10.1 After `land_keep`, who was at most `reach` - 48 outside of the drawn piece's square still is.** PROVED: a step to a place farther out
is taken back unless it leads nearer, and "nearer" means not beyond where the step began. The body's radius is 18 and a step
is shorter than 9 units, so all solids that matter are there. An exchange happens only when one stands in the new square, where the
distance is 0. It depends on everybody who moves being asked, and on 3.3. TESTED: `nobody_stands_where_the_land_has_no_ground`, and
`a_failing_disc_makes_no_hole` with 4 failing reads in 10 and 1 MB/s; `walking_goes_on_over_an_exchange` with real solids.

**10.2 `now` always names a piece that was read whole and built.** PROVED by the states: `now` changes only in an exchange, which needs
`READY`; that state is entered only from `BUILDING` by `BUILT`, and `BUILDING` only from `READING` by `READ`. `READ`, which gives the other
half away, leaves `now` alone. A new read is never asked for while one is under way: from `READING` the way leads over
`LEAVING`, which only the caller's news ends. TESTED in the same tests: the model of the console keeps account of both halves.

**10.3** TESTED: 60 walks of ten minutes with sudden turns, stops and ways along borders, solids to 1,536 around the square, pieces of 5.0 MB, a
long seek before each read, 2.1 to 5.2 MB/s, and up to 45% more time because somebody speaks: nobody was held back at 230 units a second.
At 344, the original's speed, one step in a million was taken back. With solids to 1,024 it failed: found by a walk in PCSX2 with
speech, where a piece took 3.5 s; the model of the disc had been too kind to notice.

**10.4** PROVED for places whose difference from the origin is exact, which needs both to have few enough bits: everything drawn is moved
by -origin before anything else is calculated, and after that the program is the same. In general one rounding is added, at most 1/256 unit at
R = 86,000, to the whole piece at once, not to its parts against each other. So 1.1 needs only the piece itself to lie within
18,000 of its origin. TESTED (Z), equal to the last bit: `far_pieces_are_drawn_as_near_ones`.

**10.5** Everybody outdoors is asked in every picture whether there is ground at their feet (`land_ground`, the same distance as in 10.1). Who has
none is not moved by anything that asks solids: no pushing, no fall; they go along the walking map alone (10.10). When the ground comes they are put on its floor and go on. PROVED for falling:
only `player_move` changes a height, and nobody who waits is given to it. TESTED: `nobody_falls_where_no_ground_is_loaded` with
Kilnlight's yard cut into squares, `the_kiln_is_lit_in_pieces_too` with the scripted player. With the opening's own files the deeds of a walk
through the town are the same whether a read takes 0, 45, 90 or 400 pictures. That is an observation, not a law: people who wait lose time.

**10.10** Until 2026-12-25 who had no ground stood still, and so nobody came to the player from farther than 1,900 units: the six of the last fight stood at the edge until they were fetched. Now they
go along the walking map, which is in memory for all of the land, as high as it is there, and through what the map does not know of; nobody is near enough to see it. Who has no place in the list of those
who are here goes straight on, when they travel. Without ground nobody sees anybody (10.7), so who fights there gives up after 3 s instead of 14 and goes on with their plan. TESTED:
`who_has_no_ground_comes_all_the_same`. Broken on purpose, as it was before: 963 of 963 units are left after 40 s.

**10.11** By 10.1 one may stand up to `reach` - 48 beyond the last squares, and no piece has such a place in its square. `land_home` takes the one whose square is nearest: the ground of
that one reaches there, for the one that was drawn when the save was made is no nearer. Until 2026-12-25 the game stopped there with a message.

**10.12** `who_accompanies_somebody_stays_with_them`: the player goes from corner to corner of the yard, and whoever is with them stands at most 200 away each time. The plan says
how near (`count_distance` of its target, 256 without one, as in NVForever); less than 130 is not possible for two bodies. Left 200 more behind, one runs. Out of sight one goes straight
on like everybody else (10.10), and stops as near. In the opening it is the dog that this is about: without it the teacher died in 13 of 60 fights at the last spring, with it in 2.

**10.13** The walking map knows which of its triangles hang together (`WaysTile::area`). `doors_here` finds out for each door of a new room where one stands who has come through it, and the area of
that place; `door_to` takes a door of another area than the one asked for only when no other leads there, the bot asks the same, and the compass counts such a door as ten more doors.
`who_comes_in_takes_a_door_they_get_on_from`: a hall with a closet in its corner that has a door of its own to the yard, with the player beside it; the cat comes in and goes out by the
other door. `who_follows_out_of_sight_stands_beside_the_other`: both in the yard, the player in the hall for 90 s, then in the yard: they stand 30 to 250 apart.

**10.6** Removed with the old overlay fade (`lay_over`, `LAND_FADE_*`, `since_exchange`). `shim_laws.cpp` now rejects any chain that binds a stale `PSM_16` overlay texture, so no stale picture can cover the world, the hands, or the menus.

**10.7** The solids of things go 1,536 beyond the square of a piece. `land_sees` finds where a line leaves that, and `strike` and `free_way` end there: a
shot at something farther hits nothing, and nobody sees anybody farther. TESTED: `no_shot_goes_through_what_is_not_loaded` against all walls of the yard.
Broken on purpose (the line goes on): a shot went 3,000 far through a wall at 908.
*Not promised:* somebody standing 1,600 beyond the border of the square cannot be shot at, though he is seen.

**10.8** For each triangle of the game's walking maps, its middle and three places towards its corners, in the piece of its square: the highest drawn and the highest solid surface less than
60 over the map (`outdoors feet <file>`). `fnvps2` makes no disc when it is more than 8 at 99 of 100. Now 55,715 places: half 0.0, 95 of 100 1.3, 99 4.9.
Up to 500 beyond the square, where people are seen from the next one: 5.0. Broken on purpose, with the game's own collision for rocks: 15.5.
What has holes counts as ground only where it is flat and nearer to what is solid than the ground without holes is. TESTED: `the_drawn_ground_is_told_from_what_carries`.
**On the new land** (2027-01-01) what is drawn comes from `TERRAIN.DAT` and what carries still from the piece of the old land, so the two no longer come from one model, and `fnvps2` asks the old land only. Measured with
`cargo run --release -p shapesfile --example feet -- <game> <folder with the disc's files>` on the fourth candidate of 0.1.0: 62,807 places, half 0.0, 95 of 100 2.9, 99 7.9, more than 20 at 111. The old land at the same places: 1.1, 4.6 and 67, of which 63
are among the 111. The 48 new ones are nearly all at rocks, whose level is another one in the two files, and far from the town. Seen from the eight places around, where others stand: 8.3 at 99 of 100, and that is no law.
*Not reached:* nowhere more than 20. That is so at 68 places (0.12%), and at about 58 of them in the game itself: nothing is drawn where its yuccas, slabs
and planks are solid, and its barrels are not solid. About ten are made here by leaving out triangles (the worst: a tree, a cart, two places of bare ground).

**10.9** `a_packed_piece_comes_whole_or_not_at_all`: 3,000 pieces in parts of three sizes; whole ones are the same to the last byte, and with a wrong bit in the header or in the index
none is taken. A wrong bit in the block can give a wrong letter: `room_check` looks at everything that could do harm. Broken on purpose (the header is not looked at): fails.
The disc's own pieces are read and unpacked by the same code before a disc is written.

**10.14** Nothing near by appears out of nothing. `outdoors things` makes the pieces of a way, stands on the middle of each border between two of them and looks all around (5 pictures of 512 x 448, 1,146,880 dots) with
the pieces of both sides, in which every thing has a colour of its own. It counts what is there on one side only (gone), has its leaves on one side only (bare), or is two crossed pictures on one side only (a card).
What the far land stands in for, and what only changes its edge, is counted apart. The law is broken when these three together have more than 1,000 dots a border nearer than 2,000 units; the tool then ends with an error.
Nobody can keep it at 0: each piece has its own room, and something has to give. The rule is that it gives far away, where it is small: a plant is a card below 64 pixels (it was 160), anything else below 48 (it was 96),
measured from the nearest place in the square, so what changes at a border looks smaller still from there. Broken on purpose (160 again): the first test finds a tree of 158 pixels.
This stands in place of the count of all dots that change (95 % of exchanges at most 1.5 %, never reached: 3.07 %), which did not tell a tree from the edge of a hill. *Not promised:* ruins and road pieces lose boards, and the far land moves
by about 3,100 dots a border (it was 2,700).

**10.15** Waiting for a better moment to swap two ready pieces (option (a)) never breaks 10.1 or 10.3, including at 2.1 MB/s and with 40 % failing reads at 1.0 MB/s. Option (a) was tested and **removed** because deferring `land_step`'s swap broke 10.16 (`23/28` digests matched on `$F`). Option (c) (look-direction prefetch) was also tested and **removed** because it worsened `sneak` (`late`: `7 -> 43` eyes, `6 -> 42` behind) without helping any list. With both removed, `land_step` is unchanged from an earlier commit, and `nobody_stands_where_the_land_has_no_ground` and `a_failing_disc_makes_no_hole` pass.

**10.16** All 28 errand lists (`14` lists in `tools/*.errands`, eyes and behind) matched identically with `LAND_SMOOTH` on and off (`check_28_digests.py`). The old overlay fade and `LAND_SMOOTH` switch were removed; `land_step` remains unchanged from an earlier commit.

**10.17** No picture is late because of how the land changes from one square to the next, and no shadow of the last picture is shown (`0.0 s <= 0.5 s`, old overlay fade removed). Status: `undone` until PCSX2 confirms 0 late pictures on `town`/`raid` on the release disc.

**10.18** At an exchange the mean light changes by less than 1 of 255 beyond what the walk itself changes, and the lower half of the picture is dot for dot what it is without a fade. Measured on lossless FFV1 PCSX2 films (`tools/walk.errands`): all 6 depth-tested non-negative-dither fade variants (`{1000, 1500, 2000} x {4, 12}`) failed both clauses in D3D12 (`d_all`: `-1.24..-4.29`, `d_up`: `-2.27..-8.12`, lower-half changed pixels `15,949..35,601`, plus ghosted HUD toast boxes) and `d1500_m12` also failed in PCSX2 Software (`d_up`: `-3.49`, sky `-2.39` above baseline). `mode0` (no overlay fade) passed cleanly (`0.000` delta, `0` lower-half changed pixels, `0` HUD ghost, `pre->swap` `-0.23` / `+0.42` / smooth turn; `walk-before` `FADE[8]` dropped `-9.16 / -10.24 / -10.46`). `lay_over()`, `LAND_FADE_*`, and `since_exchange` were removed entirely; `shim_laws.cpp` rejects any stale `PSM_16` overlay texture, and `law_10_18_exchange_emits_no_fullscreen_overlay` asserts an exchange frame draws no full-screen overlay quad. Status: `MEASURED`.

**10.20** `the_border_says_so_and_holds_nobody`: a land of our own whose last squares are taken away, so that nothing but the end itself stops anybody. The player walks against it straight and at a slant for some seconds, saves
there, loads, and walks back. `land_ends` tells the end of the land from a square that the disc is still reading (`slow_disc_hold_inside_map_is_not_a_border_note`). Who comes there at a slant goes on along it, and beyond the last
squares the nearest one is the one that is drawn, so nobody is bound to the one they left (`along_the_border_one_goes_on`). Squares that
the story knows and the disc has not are nobody's place out there (`beyond_the_border_one_is_still_on_the_disc`): from such a place no save comes back.

**10.21** `off_disc_door_says_so_without_opening_and_saves`. Whether a door leads somewhere is known where rooms are known, so `used` in `play.cpp` decides, and takes back that the story took it for open.

**10.22** What is found on the dead (`INAM`) is not in what they have while they live: a `THING` names it (`Placed::key`), and it takes no space among what is held before somebody changes it: `the_dead_have_what_is_found_on_them`. No
disc without the land round the town has such a `THING`.

**10.23** `full_held_list_never_drops_player_or_world_items_silently`. The lists are `held`, `values`, `ranks`, `relations` and `picks` of `Story::State`. What asks for a place in a full one does nothing at all, counts a fault, and leaves a
`Do::FULL` for the game around it, which says "You cannot carry any more." when it was the player's doing.

**10.24 Opening integrity and save bounds (G4/G4b).** Both sides of the town fight, saving, compass marks, and the 28 opening digests stay intact (or any exact difference is named and explained), with max save `<= 64 KiB` and `faults == 0` across extended walks.

**10.46 Who has a body (N1 to N9).** The story knows everybody, and `people_gather` lends the 11 bodies once a second: first to who has one and is seen nearer than 2,500 units (or was there when a moment that is loaded was saved), then to who
fights, then to who is in front nearer than 3,500, then to who has one and is seen farther away, then to the nearest. This has states that a script, the fight, the player's way and a save all change, so it has a model: `proofs/tla/Bodies.tla`,
rows N-1 to N-15 of `run.py`, where each rule is left out once. The tests in `playcheck/tests/crowd.rs` have the names of the model's laws. Seen is what is in front of the player, whatever stands between; the engine is not asked what it has
drawn, for a game that nobody looks at must go the same way. When eleven are seen nearer than 2,500 units as a fight begins, who fights waits: on ten lists (`blast`, `lesson`, `raid`, `sneak`, `town`, from the eyes and from behind) there were never more than 8.
What these ten show, with the camera's own picture and the solids of all pieces between: nobody nearer than 2,500 vanishes or appears in the open, and nobody there is ever without a body. Before, 10 appeared so (the nearest at 1,890), and some waited up to 1.8 s.

**10.47 to 10.49 Who is sent.** A script sends somebody (AddScriptPackage), and what comes after is built on when they get there: the fight for the
town begins as she who gave the lessons reaches its edge. So they have to walk there before the player's eyes (10.47), have to be there when the
others come (10.48), and everybody else who is sent has to come to an end with it, seen or not (10.49). The 14.4 seconds are the reference's
(`FINISHED_SCRIPT_PACKAGE_HOLD`), who has them from the original.

## 11. The fight of the story
Rules in `runtime/play/fight.cpp`. Tests in `playcheck/tests/fight.rs`; 11.1 in `gamedata/src/story/arms.rs`, the one crate that knows NVForever.

**11.1 As measured.** `ten_thousand_hits_and_shots_are_as_nvforevers`: random weapons, rounds, armour, skills, limbs and luck, with the
settings of the game; `fnv-combat` measured its order of steps in the original.

**11.2, 11.3** hold for numbers that no game has, too: negative ones and a thousand times too large.

**11.4 to 11.9** are played in the yard of Kilnlight against its three rats: `playcheck/tests/battle.rs`. 11.4, 11.5 and 11.7 with any input,
half of it aimed at a rat, 48 seeds of 5,000 pictures: 1,200 shots, 40 deaths, 90 dead rats. For 11.8 the test looks for the first wall itself, triangle by
triangle; in 5,500 of the lines a wall stood before who was meant. 11.9 speaks of the digest, which leaves out what chance takes: rounds and bandages.
*Known gaps:* things that are not doors stop a shot by their box, but nobody's sight.

**11.11** The number is kept with the belongings (`story::Held::loaded`), so what is saved has it. Broken on purpose as it was before: what comes into the
hand is loaded.

**11.12** `a_closed_door_hides_and_keeps_animals_out`: the player behind the gate of the coal shed, three rats before it, 30 s, 8 times. An animal that
cannot go on stays where it is and is not put at its goal, as people are. Broken on purpose: rays for sight pass doors; animals open them.

**11.13** Measured is how far each point of the body is from the plane of the ground, against the same on even ground: within 1. The ground is that of the
one triangle under the feet, looked for once, with one ray: over an edge a body still lies straight. Broken on purpose: half of the turn; the wrong
way round; the height of the ground left out.

**11.14** The skin is that of the animation: a head turned to somebody and hands that move with a line (14) are only shown, or the fight would depend on what is
seen. Dead actors are also hit where D1 places them, never at a ragdoll pose (19.31). What a shot meets is held against a slow and simple way: every triangle of everybody, with another formula and in `double`. Left out for speed are
who is not near the line (first the ball, then the box of the pose, both in the file of the body; then balls around the bones as they are), who is behind what
is met already, and triangles whose three points are on one side of the line. The balls around the bones are exact. The box has room for what is between two
stored poses and between two movements, which is tested, not proved. In the hunting lesson 160,752 lines at everybody near the player met what the slow way
meets, but for one at 4,000 units, which the code before got wrong as well. Broken on purpose: a box a third too small; the side test with its margin the wrong
way; bones and points kept from an earlier step; the farthest first; balls a third as large.

**11.15** `ten_thousand_are_noticed_as_nvforever_says`: `runtime/play/notice.cpp` against `fnv_game::detection`, half of the cases with other settings; 0.00011 apart
at most, and the same of the three answers. Our defaults are held against NVForever's in the same test. Left out: the perk that hides running, and what
covers a sound, which the opening has not. What goes into the formula is ours: the light is that by which people are drawn (1.10), what is worn is what is worn on
the chest, and "runs" is a stick pushed more than six tenths. Measured is only for whom it matters: those who would fight, about the two nearest whom they
would, and about the player who sneaks. A ray is sent only if the answer hangs on it. Who has an enemy looks all about for 3 s after losing sight.

**11.16** `who_creeps_up_from_behind_strikes_from_hiding`, at three lengths of a picture, and `a_shot_from_hiding_needs_both`: a rat with its back turned is struck from hiding and had no enemy before;
upright it turns on the player from 600 units. Broken on purpose: every blow of who crouches counts as hidden; nobody looks at whether the player crouches.

**11.17** `the_button_makes_the_player_crouch_and_stand`.

**11.21 to 11.25**, the guard: `playcheck/tests/guard.rs`, 11.21 `ten_thousand_guarded_blows_are_as_nvforevers`. L1 with bare hands or something that strikes brings the guard up in
0.12 s, and it counts once it is all the way up. It stays down while a blow is on its way or swings back, and while it is not all the way down no blow begins.
A blow comes from in front when it comes from less than 90 degrees aside of where the guarded one looks. It costs 1 - `GUARD_STOPS` of what the armour let through,
whoever strikes. Others make up their mind twice: when their own blow would begin, and a moment after a blow at them has begun (0.12 to 0.35 s, when they look
that way); how likely and how long is in the table MANNERS. Heavy blows, which break a guard, are not there for anybody: the engine has none.
In 72,000 pictures of any input the guard was up in 7,104 and a blow under way in 6,924, never both. The old rat of Kilnlight takes 21 health with three blows, and 8 to
10 behind the guard. Broken on purpose, and a test failed each time: half as much stopped; a share over 1 heals; only 60 degrees to a side; a blow begins behind the
guard; the guard comes up during a blow; others strike from behind theirs; shots are stopped; blows from everywhere are; it counts before it is up; a gun guards; the
file is not asked; others guard themselves against guns; who was stopped strikes on; L1 does nothing. Two of these no test noticed at first, and got a sharper one.

**11.26 to 11.32**, throwing and blasts. R1 held draws back, letting go throws: half of the record's speed at once, all of it after `THROW_WIND_UP`
seconds. Gravity, bounces and rolling are those of `fnv_combat::projectile`, blasts those of its `blast`, mines those of its `mine`; the numbers are in the
table THROWS and in the settings from `THROW_FALLS` on. A blast is as strong as at the nearest place of a body, from the middle to a quarter at its edge, and
it reaches a body when the way to its knees, its middle or its head is free from where it went off, or from 16 units above. Only the room and closed
doors shield. The land ends in a wall where nothing is loaded. *Who throws:* as in NVForever, and as was seen in the original, somebody with a gun does not
throw what else they carry; only who has nothing better in the hand does.
Tests: `playcheck/tests/blast.rs`, `gamedata/tests/flight.rs` and `gamedata/src/story/arms.rs`.

**11.26** `nothing_thrown_gets_through_a_wall`: five kinds of things in 850 rooms made by chance, turned, with a wall through the middle, pillars and boards, at up to
20,000 units a second. Rounding was what let some through: a ray that begins on a surface, or a millionth behind it, does not meet it. So nothing stops within 0.02 of one, and
the little way off a surface is looked along too. `a_closed_gate_shields_and_everybody_hears_it` for doors. **11.27** `it_flies_as_nvforever_has_it`: 600 throws in rooms with walls
beside its `Projectile`, 1.7 units apart at most in all but one, which met the other of two walls on an edge. **11.30** a blast on land that is no longer loaded does nothing to
anybody. **11.31** `nothing_thrown_is_lost`: 302 throws with any input, and what lies there is in a save although the game goes on with it lying. While something flies or is drawn
back nothing is saved. 32 breaks, and a test failed for each; for three of them (one step for a whole picture, only the middle of a body is looked for, a mine that feels in the
air) only after the tests had been made sharper. *Known gaps:* what others threw and nobody set off is gone with the room; who is asleep does not wake from it.

Broken on purpose, and a test failed each time: resistance over 100 percent taken as it is; the cone twice as wide at its edge; the least damage
21 instead of 20 percent; shooting without rounds; a dead one still counts as an enemy; nobody gives up; a door does not end a fight; walls
farther than 300 units away stop nothing; nobody comes back; the planes of the screen and the safe planes as if nobody aimed (1.1, 1.3).

**11.18** `who_has_a_gun_shoots`, a rat with a peg gun, near and far; `who_has_a_gun_shoots_at_who_runs_round_them`: also at arm's length, where one step aside is a large turn. **11.19** `a_shot_meets_the_player_where_they_stand`: the box of the body is worked out again in the test.
**11.20** `the_weaker_flee`, with a gun and with teeth. Broken on purpose, and a test failed for 16 of 17: rounds not counted, no height, no spread, no pause; health, weapon or
teeth not counted; the box too narrow, too high for who crouches, no head, through what stands before, the player's own shot; and for 13.16 the file not asked, a new entry
each time, another's entry, the rank lost. Not noticed: that the first shots of a fight go wider than later ones.

**11.33 to 11.38** are in `runtime/play/stand.cpp`, and `playcheck/tests/fighters.rs` asks for them with three people of clay and the measure of `fighters.md`; `playcheck fighters` asks the same of the game's own.
The line of 11.33 is that of the shot, from the same muzzle, asked for once just before each shot; the cone is not, so a pellet that goes wide can still hit a friend. In the same step
others still go on, so 1 shot in 300 is found with a friend at its edge afterwards. 11.34: cover hides the chest and the head from who is fought, not from others. Who shoots over a low wall stands in the open for the
measure. 11.38: a look that finds nothing left waits for the next step, so with many who fight they find their places later, not dearer; the player's own shot is not among the 24.
**11.47** `who_strikes_goes_on_where_the_map_ends`, 60 to 140 units beside it.
**11.41** is `halts` in `stand.cpp`: once in 0.3 s it asks for the line, and it stops for one burst. Who has not shot for 2.5 s is also content with 10 units beside a friend instead of 18 (11.33): the measure's 8 stay free.
**11.39 and 11.40** are `forgives` in `runtime/play/minds.cpp`, after NVForever's `provocation.rs` and `combat_group.rs`; the tests are in `playcheck/tests/battle.rs`. NVForever counts for every pair. We count two for
everybody, the player and all mates together, since hits of other friends and allies never count there either.
Broken on purpose, and a test failed each time: no look at the line; nobody uses cover; nobody steps aside (5 of 7 tests); nobody stops on the way; shots without a limit of lines.
*Known gaps:* nobody crouches; nobody goes round their enemy on purpose; nobody heals themselves; things that are no doors do not hide anybody from a look (as in 11.8), but stop the shot, so who stands behind such a thing is shot at from another place.

## 12. Saves
Tests: `playcheck/tests/saving.rs`, in Kilnlight, and `keeping.rs`, with cards made of code. In PCSX2, with cards whose images are read without the
engine: `tools/saves.py`. Formats: `format/save.md`; why it is done this way: `saving.md`.

**12.1** is meant for scripts: who stood in a trigger does not step into it, whoever sat sits, and a plan that was done is not told as done
once more, also when the player has only left the room. *Known gaps:* who was on the way sets out anew from where they were; a round of several
places begins with the first one.

**12.2, 12.3** The errands of the whole tale, with a save and a new start every 11, 17, 29, 47, 100 or 333 pictures; and the tale once for each picture at
which one can save, 947 of 1,343, with one save there. `playcheck <folder> <errands> each/1` does the same with any files: the opening comes to its end
from all 2,719. In 17 of them one bird has not flown away, for it does so only when somebody comes near, and where it walks until then is chance. The
state is the same byte for byte, but for one flag: a door that somebody would have shut soon is shut. *Not kept, and not missed so far:* smoke, what is
flying, where somebody looks, how long somebody still waits. *Known gap:* a way that is being looked for is looked for anew, so with a save every four
pictures nobody gets one.

**12.4** Every bit turned, every length cut, halves of two saves, and saves of another story or version. It rests on the CRC-32: of damages that are not
made on purpose, it misses one in four thousand million.

**12.5 to 12.9** The order of what is done to the cards is in `runtime/play/keeper.cpp`, which knows no console; so the test can cut the power inside of every
write after every number of bytes tried, with the old end of the file behind it, nothing, or zeros, and exchange the card before every step.
ASSUMED: a write to one file changes no other one, and a card that is exchanged says so when it is asked (`STILL`). The one hole that stays is between that
answer and the write that follows at once.

**12.11** The list is in `save_can`. A page whose talk is over stays for one more picture; then one can save already. The book and its two pages for a new level are in the list since 28 December: one who saves has left them, for a load closes them, and nothing in the game can save while they are open. `one_saves_only_in_a_calm_moment` came on it when the story of the small game began to end with the cap put on from the book (16.7).

**12.20** What is looked at: `WHERE` in `runtime/play/keeper.cpp`, 80 pages: the head, the lists of clusters, the folders' list, and samples of the first files' room. A page that
cannot be read counts as something. A driver that merely says "not formatted" is not believed: it says so too of a card whose first page alone is lost, with all saves on it (`saves.py somethings`).
**12.21** The console's driver writes the head last (read in the machine code of ps2sdk's `mcman`, not seen on a console); the test cuts in that order and in others.
**12.25** Dying is tried in PCSX2 by writing the player's health; that the enemy's shots lead there is 13's matter. What was loaded counts as saved by hand.
**12.27** Matching NVForever `Game::player_in_combat` (`awareness.rs:1673`) and `fight_reaches_player` (`awareness.rs:1811`), `save_can` inspects only active loaded walkers in `g.people.list` (`!w.waits`, visible, not `DEAD`/`GHOST`/`ASLEEP`, health > 0, `enemy == player(g)`), so unloaded, waiting, dead, ghost, sleeping, or hidden actors cannot block saving, while active shooting or running attackers always do. `inactive_or_unloaded_enemies_do_not_block_saving`, `nobody_saves_while_somebody_shoots_at_them`, `nobody_saves_while_somebody_runs_at_them`.

**12.28** NVForever ends a fight only by its timers for who has lost the other (15 s, then a search), so its fleeing actor who still sees the player keeps `player_in_combat` true. In a room with two
corners that is for good, and saving must never be dropped; so this rule is our own. Who runs away (`Foe::FLEES`) cannot strike or shoot, and as soon as they take heart they are an
enemy like any other. Whether they see the player is not asked: from a corner they nearly always do. Nothing else about them changes, and the save has them as an enemy. `who_runs_away_keeps_nobody_from_saving`; 600 chance
games in Kilnlight: 5 without a moment to save before, none now. Broken on purpose: at once instead of after 20 s; whoever has just struck; who fights as well; never. Each was noticed. 600 chance games in Kilnlight: 6 ended without a moment to save, now 0.

**12.29** `save_take` and `play_begin` put what was loaded, or the state in which a new game begins, where the last calm moment is kept. `who_dies_right_after_loading_is_back_at_it`, `who_dies_before_any_calm_moment_begins_again`.
**12.30** What must stay where it is in every version's header: `format/save.md`, where each release has its row. `a_save_of_another_version_is_named`, `the_release_and_its_saves_are_written_down`.
**12.31** `of_two_saves_of_another_version_the_older_goes_first`, with the newer one in either place. It failed before the mend.
Broken on purpose for 12.20 to 12.26: 12 breaks, a test failed for each. Broken on purpose: what was loaded is not kept (stays dead), what lay there before is kept (breaks off). Both were noticed.

Broken on purpose in three rounds, 120 breaks, some of them twice: a test failed for 80 at once, 4 did not build. The 36 that nothing noticed asked for some
twenty more tests, and four of these found faults in the unbroken code (`bugs.md`). Every break has its test now, but for one line that turned out to do
nothing and is gone.

## 13. Making things, and who is where
Tests: `storycheck/tests/small.rs`; with the buttons alone `a_glaze_is_mixed_at_the_bench` in `playcheck/tests/menus`, and the tale of Kilnlight, in which
a glaze is mixed between two others of its errands. The recipes page is one of the pages of 9.1, 9.3 and 9.4. What is made is kept by a save (12.3).

**13.1** `making_takes_and_gives_what_the_recipe_says`: random belongings, some near the largest number, and random skill; nobody else's belongings change.
`a_glaze_that_finds_no_place_costs_nothing`: when the list of all belongings is full, nothing is taken.

**13.2** `a_bench_shows_what_can_be_made_there`, and `makeable` in the test above. A recipe may name one thing twice.

**13.3** `reeds_are_picked_once`, `what_a_script_holds_fast_is_not_taken` (it fails without things in `Story::refuses`, and without the exception for them in `Activate`). This is also what keeps a picked plant from being picked again. Chests are not meant.

**13.4** `everybody_is_in_the_square_where_they_stand` in `playcheck/tests/saving.rs`. Places in two worlds, or indoors and out, are 1,000,000 units apart.

**13.5** `both_sides_of_a_door_have_one_lock`, and `locks_are_checked` for the file. That the game itself does so was seen in two places by those who write
NVForever: a door without a lock of its own reads as locked when its other side is. That unlocking one side unlocks the other they only suppose; here it follows
from the story, which unlocks the outer side of a house where one is meant to come out again.

**13.6** `who_may_not_walk_uses_nothing`. That this is so in the original is documented in the controls notes of NVForever. The other way to be held for good, a script
that never gives the walking back, is looked for by `playcheck tries` in everything that one can touch, not proved.

**13.7** `a_talk_is_a_talk_whoever_begins_it`: she comes and speaks, or is spoken to on her way. Somebody sent with a topic of their own still has that to say.

Broken on purpose, 22 breaks for 13.1 to 13.4, 3.5, 9.1, 9.3 and 12.11: a test failed for 15 at once. Of the 7 that nothing noticed, 5 have a test now: things made
are not counted, a refusal gives no sign, the list is not made anew, one bench shows the recipes of another, two worlds hang together. One was a line that
did nothing and is gone. One has no test but the second lesson itself: the player of code taking the wait for a way for being held up.

**13.13** `a_thing_hears_once_when_somebody_comes_by_it`: by a script, one piece or several, a list, all that somebody has, bought, made; `what_is_taken_out_of_a_chest_hears_of_it`
in the menus' tests. NVForever is the model: as often as something came, not as often as there are pieces, and nothing for what is put into a chest, sold, or handed on by
`RemoveMe`. What such a script gives itself is heard of within it (`what_a_taken_thing_brings_is_heard_of_too`): sixty things that each bring more, and one that brings itself,
which ends where scripts within scripts do. Broken on purpose, and a test failed each time: all told inside each other; those lost for which there is no place; one made twice in
one recipe told twice; what is sold told too.

**13.14** `two_people_talk_by_turns`, `a_talk_of_two_ends_when_one_is_gone`. The order is NVForever's: first a line that follows, then one of the topics it leads to, by
chance, but none that they had. What a script says with `SayTo` leads to nothing, as there. Two things are ours: 12 lines at most (the longest of the opening has 2), and
the player ends a talk that a script began too, which NVForever lets go on. Whose turn it is by the record (the same speaker again) is not in the story's file.
Nine breaks, and a test failed for each: a topic twice, the last one again, no bound, the same speaker, the dead and the gone answer, a goodbye that leads on ends it,
the player does not, always the first topic.

**13.15** `a_weapon_hears_whom_it_hit`. As the other events of a hit it comes before the health is taken. The two weapons of the opening that have such a script ask
whom it was (`GetOwnerLastTarget`): `a_weapon_can_ask_whom_it_hit`. Their scripts do what they should only in a game that was converted since the engine has it.

**13.16** `groups_and_ranks_are_what_was_said_last`: 400 orders of scripts by chance, all groups of three people asked after each, saved and loaded in between.

**13.17** `nobody_jumps_onto_a_chair`: 13 times in 400 s, every point of the skin less than 40 from where it was a picture before. For the rules they are there at once
(`Walker::glide` is only for what is seen or hit), so nothing else plays differently. Who is stuck and is helped onto the seat still jumps.

## 14. Sounds
The game's own sounds (`runtime/core/bank.h`, `format/sounds.md` version 2) and the mixer that gives them voices (`hear.h`). Tests:
`corecheck/tests/bank.rs`, with files made there, and `playcheck/tests/noises.rs` for what happens in play. In PCSX2: `tools/sound_check.py`.

**14.1** `bank_open` takes no part whose data and those of part 0 are more than `SPU_MOST`; `bank_take` no recording that reaches beyond its part. The room's part begins
where part 0 ends. `bank_blocks` refuses every block whose mark is not 1 at the end of a recording and 0 before, so the SPU2 cannot run on into the next one. That
`SPU_FIRST + SPU_MOST` is below the first ring of speech is a `static_assert`.

**14.2** Any other damage may be let through, but then 14.1 holds and no volume or pitch is out of range.

**14.3** Over 5,000 steps with sounds at random, and orders that are late in one step of three: what a voice plays changes only with its bit in `start`.
What waits for its order does not grow older, or it could end before it began.

**14.4** What a voice is worth is how loud it is now, times the weight of its kind, times what is left of it. At most four voices play the same sound.

**14.6** Steps count by the way gone, so who stands is silent. Of one shot at most three hits are told. Death is told instead of pain, not after it.
*Known gap:* the menus make no noise themselves; `noises.cpp` compares them with the step before. A press that changes nothing is heard only if it is CROSS.

**14.12** The driver keeps two rings, 0x188000 to 0x190000 for speech and from there to 0x1a0000 for music; an order brings data for one of them, for speech first.
`corecheck/tests/music.rs` carries the console's own orders (`speech_order`, `music_order`) out in an SPU2 that follows the marks in its memory and nothing else, for
24 minutes of lines, files and changes of place at random. Every block that a voice plays is compared with the disc. Memory behind both stages must stay as it was.

**14.13** There is one queue for the disc (`core/reads.h`): speech, then files, then music, one read of at most 32 KiB and its sector at a time. A read that has begun cannot be
taken back, so its length is what anybody can lose. Music asks only after 0.4 s in which nobody else wanted anything, so it does not get between the reads of one file.
While the place is changing (`here.place < 0`), no new music read is asked and any unstarted queued read is dropped; an in-flight read finishes cleanly.

**14.14** A voice is held, stopped or started only at a loudness of 0; the test looks at every order. `static_assert`: from 1.6 s of sound left, going down takes 1 s, and 0.5 s are
the driver's reserve. Four staging pieces in main memory (`MUSIC_SLOTS = 4`, 136 KiB) feed the 64 KiB SPU2 ring; the next piece is asked for as soon as one slot empties, so the ring and
stage hold 11.65 to 14.34 s at 24,000 samples a second (no starvation for a 6.5 s file read, and `flow.music_least_us` tracks the least buffer ahead while audible). Fade-out underflows
(`here.place < 0` or `wanted != tune`) are counted separately in `Music::fade_starvings` and still fade the voice before it is held.

**14.16** An option of 0 reads nothing from the disc.

Broken on purpose, 45 breaks one at a time: 26 in the bank, 13 in the mixer, 6 in play. 3 did not build at first and were written anew. 15 no test saw
in the first round: a name of no sound, the version, a rate, recordings in disorder, more cubes than fit, a usual surface that is not there, the
bank or the map of a room that was left, a sound for everywhere cut off by a room change, loud beyond its distance, a door told in every picture while it moves,
the cry of a person, more than three pellets, steps on the spot, and pain besides death. `every_rule_of_the_file_is_checked`,
`who_leaves_a_room_hears_nothing_of_it_any_more` and more in `noises.rs` are there for them. Now each fails a test.

Broken on purpose for 14.5 and 14.12 to 14.17, 42 breaks one at a time. 5 no test saw at first. Four have a test now: the silent music plays on, a room with the same choice begins anew,
a loop of an odd length, and the list of sources that a left room keeps (`bnk_refers` looks for any pointer of the bank that leads to memory given away). The fifth was a second place
where a wish ended the quiet time; it did nothing and is gone. A loop's missing mark let a test wait for ever; now it fails.

## 15. What lies about
Tests: `playcheck/tests/loose.rs`, in the rooms, the yard and the made-up land of Kilnlight, and `what_is_taken_out_of_a_picture_is_gone_and_nothing_else` in `corecheck/tests/land.rs`.
Compared is every corner, place, picture, colour and alpha, with the room's file, in which the test hides the thing's runs in its own way: in the corners. VU1 and
the cutter read the same packet.

**15.1, 15.2** A thing is hidden by the alpha of its corners alone (`core/loose.h`), so nothing can move. Whether it is hidden is asked of the story (`Game::visible`) and kept nowhere else:
who loads a save has the picture of that save. `a_picture_is_as_the_story_whatever_moment_one_goes_to` goes to and fro between saves.
*Depends on:* nothing else writes the alpha of a room's corners; the GS leaves out what has none, and writes no depth for it. All the room's drawing asks for that.

**15.3** Pieces that were made ready before the thing was taken, and those that come afterwards.

Broken on purpose, 9 breaks: hidden only in the packets or only in the vertices, never shown again, one triangle too many, only the first run, half of the alpha left, not asked
after a room was loaded, not found by the cross; a test failed for each of these. Nothing noticed that a thing which is switched off but not taken stayed visible: there is none, because the
converter gives everything that a script switches a model of its own.

## 16. Trading
Tests: `storycheck/tests/trade.rs` for the rules, on the small story, whose potter sells from a chest that nobody sees; `gamedata/tests/barter.rs` against the source of NVForever itself;
`one_buys_and_sells_on_her_page` and `a_seller_with_too_much` in `playcheck/tests/menus` for the page, which 9.1 to 9.5 hold for as for every other; and the errands of Kilnlight, among
which are a sale and a purchase, so that 12.2 and 12.3 are tested with them.

**16.1, 16.2** Everything is looked at before anything moves: what is there, what can be sold, the money, room for each thing and in the list of all belongings. After that no step can
fail. The money is moved by the same function as the things.
*Depends on:* nobody else changes belongings while the page is open; time stands still there.

**16.6** The console cuts off what a PC rounds, and prices lie on halves. So they are reckoned with `double`, which both do alike.
*Differs:* our things do not wear out, so they are priced at their whole value. NVForever's formula takes 0.07% off a weapon or armour as good as new.

Broken on purpose: 26 times. Tests noticed 19 at once. Of the other seven, six showed gaps, and have tests since: a list of belongings that is full, what is worn by a seller without a chest,
a chest that does not say it is refilled, a script's discount, more chosen on the page than there is, and taking off what is sold while it is worn. One is no mistake: when the first look at the seller's
money is left out, the function that moves it still gives no more than is there. Who has nothing to say is looked at by `who_has_nothing_to_say_is_offered_nothing`; without the flag it fails.

**16.7 to 16.9** What is worn has twenty places on the body, one bit each (`format/story.md`), and they are kept apart from the game's data to the engine: a hat is a place of its
own, not the upper body. The rule is written down once, on the twenty bits, in `storycheck/tests/places.rs`, and whatever the engine does is compared with it after every step.
*Putting on:* a thing goes off when it shares one place with what is put on. What has no place at all is worn beside everything and protects nothing.
*Who is not the player:* their list dresses them when it becomes their own (`Story::own`), the best armour first at each place, the first of equals; before that protection picks the same way.
*A head:* `off_with_the_head` (`runtime/story/file.h`). Head, hair, headband, hat, glasses, nose ring, earrings, mask and mouth go; nothing that also covers the upper body. The
rule itself is asked on every pair of places and on 20,000 random sets (`with_a_head_come_off_the_places_on_it_and_only_those`), and what a head that comes off does is seen in `sever.rs`.
*A blow:* each thing that is worn and covers where it landed loses the same share.
*Saves:* a save keeps for each thing whether it is worn, and never the places. One of a file of version 17 is not read: a save holds the sum of its story file, and it is shown as
a save of another version. The state is 144 bytes larger than before (`WORN_MOST` 30 for 18), so the game must give the story what `Story::needs` says.
*The small game:* Kilnlight has a cap of its own by the door of its hall (`kilnlight/src/tale.rs`), on the place of the hat and of no other part of the body. It is part of the
picture of the room until it is taken. The errand `WEAR` of `runtime/play/bot.h` opens the book, goes to the page of belongings and crosses the row: on, or with the number 1 off.
The whole story's list of errands ends with the cap on the head, and a save of that moment has it on too (`playcheck/tests/cap.rs`).
*Not asked:* how what is worn at a place is drawn on the body; nothing here reads the places for drawing.

## 17. A picture is made while the last one is drawn
`runtime/core/turns.h`, and `runtime/ee/renderer.cpp`, which hands them to the graphics chip. Tests: `corecheck/tests/turns.rs`.

**17.1** The chain refers to four things. The packets of a room, of a piece of the land and of models are written when they come from the disc. The chain itself and the packets
in which a person's skin moves are written for each picture; they exist twice and are taken in turn. Textures are sent when a room is loaded or a piece exchanged. What lies
about is taken out of the room's packets when somebody takes it. So everything but the turns waits for the chip first (`renderer_wait`): `renderer_load`,
`renderer_exchange`, `renderer_shows` for `play_loose`, and `load` and `dress` before they give memory away.
*PCSX2 hides a mistake here:* it draws at once, so a picture is right there even when its memory changes too early. Therefore `playthrough.py ... ahead` makes every picture ahead and
adds up all that a chain refers to, once when it is sent and once just before anything may change it.

**17.3** Let T be the time of a picture, two fields, E(i) and G(i) what making and drawing picture i take. `pace_step` goes ahead when E + G of the last known one is above 0.9 T. The
first one ahead begins when the last is seen. Picture k after it is drawn in time if E(0) + ... + E(k) + G(k) <= (k + 1) T, or if the chip was busy until the last field, when G(k) <= T
is enough. With E <= 0.95 T, and E(j) + G(j) <= 0.95 T + 0.05 j T, the sum is at most 0.95 k T + 0.95 T + 0.05 k T <= (k + 1) T. Back again it goes after 61 pictures in a row below 0.8 T.
What jumps by more, a shot that throws sparks into an empty picture, can make one picture late, as before.

Broken on purpose, 12 breaks: 11 were noticed at once. The twelfth, room for the packets of the first body only, is noticed since the people of the test are not all of one size.

## 18. Corners in whole steps
`converter/crates/room/src/packet.rs`, `runtime/core/packet.h` and `packet_ready` in `writer.h`; `format/room.md` has the layout. Tests: `packet.rs`, `corecheck/tests/laws.rs`,
`corecheck/tests/land.rs`, `playcheck/tests/loose.rs`.

**18.1** The step is the finest power of two from 1/256 with which the batch's box is at most 65,534 steps wide and at most 2^23 from zero. So nothing is rounded that an f32 could not
hold, and what a corner is moved by is seen only if a dot of the screen is smaller: 1/32 of a unit for a batch of up to 4,096 units.

**18.2** Every corner is rounded to the coarsest step of all batches that have it, before the batches are written, and steps are powers of two: so it is a whole number of steps in each.
The VIF adds the batch's beginning to it as a whole number (STROW), so VU1 gets begin + s16, at most 2^23, which `itof0` holds exactly; the matrix is multiplied by the step, a power
of two, which only moves the exponent. So the same corner gives the same bits on the screen whichever batch it is in, and the cutter, which computes (begin + s16) step as a float, gives them too.
With the beginning in the matrix instead it does not: tried in Python with truncated arithmetic, 0.3% of shared corners landed on another sixteenth of a dot 500 units from the
origin, 4% at 8,000, 14% at 30,000.
*Depends on:* a room is cut into triangles that share whole corners. Where the game's own parts only touch, nothing is shared, and a gap that was there stays.

**18.4** Let a file have passed its check. Its packets lie behind all its tables, one after the other, none in another (`batches_right`), and `packet_ready` writes only into the packet, at places that its count
gives, which is one of 3, 6, ..., 72: 20 words, which are all but the corners. So no table that was checked can change, and no word of the file is left where the VIF takes an order.
What the file still says is where corners are, which picture and which colours; VU1 leaves out what lies outside of its limits. A room's cast holds the models: `pack_check` wants nothing else where they lie.

**18.5** Solids are counted from their lowest corner in 16 bits, with the finest step from 1/256 that reaches over all of them: 1/8 or 1/4 of a unit for a piece of the land. The converter moves the
corners first and makes the cells of the grid and the normals from the moved ones, so sections 3, 4 and 5 are about the solids as the file has them, and their tests now judge by those. Origin and
corners are whole steps of at most 2^23, so `Solids::open` gives exactly the converter's numbers. A normal of 16 bits is wrong by 0.00002, which over a floor 4,000 wide is 0.1: therefore
the height of a floor is reckoned from the corners, and the camera's ball allows for it. Boxes are compared in whole steps, a step wider than asked for, so nothing is passed over.

*Broken on purpose*, 19 ways: rounding down; each batch rounding for itself; a texture moved by part of a picture; a wrong beginning or no end of the VIF's adding; the texture's size or blending left out; packets in
each other, past the end or under the tables; a step that is no power of two; a box too wide; models over bodies; the wrong corner hidden; solids passed over too early, with too many steps or in cells made before
rounding; the floor from the normal in the file; the second part of VU1's program not sent. Tests noticed all but these: the texture's size, the box, the models and the
program's second part passed unseen, and blending left out was refused by the compiler, which found a number unused, not by a test. Box and models have a test since; both were
broken again on the 24th, 18:30, and are noticed (the box only after its test took the right number for the step). Without the second part, tried in PCSX2, everybody
and what one holds in the hands is gone from the picture, while `tools/smoke.py` still says ok: no test sees it. Nor does any see the texture's size.

## 19. Life in people
`actor/tests/life.rs` with made-up bodies whose bones lie in any way, and `playcheck/tests/life.rs` in Kilnlight.

**19.1** `a_face_at_rest_is_where_it_always_was`. A share that is 0 is not multiplied but left out: for a face, a turn and an act alike.

**19.3** `actor_extent` adds the longest that each bone can be away from the one that carries it, then the point's place in the bone, then the longest way of a face's
point. No turn of any bone makes a chain of them longer, so it holds for every act, too; acts never move a bone's place.

**19.4** The limits are for the face against the bone that carries the neck: 60 degrees aside, 30 up, 25 down, more up or down when the back leans, nothing for who lies. Where the
animation itself is beyond them it is left as it is. The test measures 0.12 units beside the player after three seconds, from 60 to 260 units away.

**19.5** 80 bodies, places of the player that jump, animations that change in between, steps of 1/60 to 1/10 s.

**19.7** `the_story_does_not_depend_on_what_faces_do`: one game nobody sees or hears, beside one with all of it, compared in every picture. The four lists of errands have the
digests that they had before there was any of this. Which act and when an eye closes comes from the clip, the clock and the person's number, never from the story's own chance.

**19.11** The largest turn of a bone in one picture is measured: about 0.2 with acts whose own turns are up to 0.1 a picture. `one_turn_passes_into_another_by_the_short_way`.

**19.16** A hair layer whose vertices stand more than 0.65 units from the head skin on average and more than 55% of whose triangles stand off it (`face::is_shell`) is painted onto the scalp only (full reach 4.2 units behind the ears, nothing on the face or neck), kept whole instead of pruned to flat triangles, and simplified by geometry alone without `Prune` (`reduce::lessen_kept`). Non-shell hair layers follow the previous path unchanged, so the 5 clean player looks and `00104C67`, `00104C7F` remain byte-identical. Tests: `a_standing_hair_shell_stays_off_the_face_and_neck`, `a_hair_shell_is_not_pruned_to_nothing`; `every_look_of_the_player_is_whole` (ignored, needs the game) passes all 8 looks within `format/actor.md` limits (shell looks: 212,672 to 212,752 bytes, 88 to 96 hair triangles, 0.89 to 1.09 grown, 0 holes).

**19.17** Each `MEnn.DAT` holds a `WARD` v1 container (`actor::ward`, `format/actor.md`) with bare underwear (`id = 0`) and every body armour (`ITEM_WORN`, `body > 0`) obtainable in the opening story through placed items, chests, NPC inventories, lists (recursively expanded with cycle guard, 45 armours in opening `STORY.DAT`), recipe outputs, or script literals, each stored as a sector-aligned `ACTR` v3 entry. `opening::check` refuses any disc whose `MEnn.DAT` is not `WARD` v1, lacks `0` or any obtainable armour, or has an entry with `0` corners or `!(height >= 120.0)`. `runtime/ee/game.cpp` reads only the single entry matching `game.story.on_body(play::player(game))` (falling back to `0`) so memory stays equal to one `ACTR` entry, reloads immediately on suit change (`looks_new`), and preserves `game.loose = true` across reloads; plain `ACTR` v3 remains accepted in `read_me`. Disconnected suit parts exceeding `MOST_THING_WEIGHT / THING` are returned to `Group::Rest` (`unmark_full_suit`) so locking cannot exceed the triangle budget or prune the head. Tests: `ward_packs_selects_falls_back_and_passes_plain_actr`, `ward_rejects_bad_containers`, `reachable_body_armour_is_packed_into_player_me`, `check_looks_complete_refuses_missing_armour_or_bad_entry`, `a_full_suit_thing_is_returned_to_rest`; `a_player_wearing_00104184_differs_from_bare` (ignored, needs the game) confirms all 8 looks keep head, height >= bare - 3, >= 1,000 triangles, and <= 222,032 bytes.

**19.18** Outdoors (`000DA726`), people and machines named as dialogue speakers (`line.speaker`) get `TALKER_TRIANGLES = 1000`, machines `MACHINE_TRIANGLES = 1200` (within the player's own 1,200 so `turns.h` moving-packet allocation does not grow), leaving other outdoor bodies at 600. The screen of such a machine is 130 dots wide on the television in a talk, so its picture has a sheet of its own (`MACHINE_SCREEN`, 128x128; with the game `a_screen_with_its_own_sheet_has_as_many_texels_as_dots`), paid for out of what the graphics memory has left before the sheets of people grow. On the final opening disc (`behind` view, full-head `ME00`), 8 outdoor talker bodies are built at 1,000 triangles, and PCSX2 playthroughs run `town` (100/100 errands, 0 of 40,349 late) and `raid` (95/95 errands, 0 of 43,261 late) with 2,850 KiB free outdoors (strictly > 2,560 KiB). Test: `outdoor_talkers_picks_everybody_who_speaks_by_name`.

**19.19 Grounding the dead.** Non-creatures with `ANIMATION_LIE` (role 5, already present in all 28 `CAST*.DAT` and 8 `ME*.DAT` human bodies) blend into it at `t = 0` when dying instead of rotating a standing pose; creatures and bodies without `ANIMATION_LIE` blend into `ANIMATION_IDLE` at `t = 0` and roll via `lay()`. Someone killed while sitting on a chair (`w.sits == 1`) leaves the seat immediately (and dead bodies are not re-seated in chairs on `appear()`), while those in beds (`w.sits == 2`) stay lying as they are. `people_rest()` runs strictly once per death with zero extra `Walker` or static BSS bytes, casts up to 15 downward rays outward from center (11 along the major axis stepping by at most `22.0` units to catch stair nosings while rejecting adjacent tables/counters/ledges, plus 4 side rays referencing their adjacent spine samples), keeps the center ray's plane on smooth slopes (`center_n[2] < 0.995` with >= 3 aligned hits), otherwise fits a least-squares plane in `double` raised by the highest hit residual onto stair edges, and stores perpendicular lift `nz * (a_z - feet[2]) - low[2]`. `lean()` shifts along the local ground normal, and both `people_show()` and `near_walker()` (`runtime/play/strike.cpp:113`) extend their culling/broadphase radius by `fabsf(w.ground[3])` when `w.down > 0` so lifted corpses keep laws 1.6 and 11.14. `dead_people_lie_relaxed_and_on_the_ground`, `dead_creatures_do_not_sink_into_the_ground`, and `seated_person_killed_in_one_shot_lies_on_the_floor` in `playcheck/tests/bodies.rs`, plus `the_dead_lie_on_the_slope` in `battle.rs`.

**19.20 Speaker turns.** While `talk.who == w.who`, standing speakers turn toward the player at `TALK_TURN = 16.0` rad/s (about 0.19 s for 173 degrees); seated speakers keep their seat heading and turn their head via `life_show()` within law 19.4 limits. `speaker_turns_to_player_and_seated_speaker_turns_head` in `playcheck/tests/bodies.rs`.

**19.21 Held weapon anchored in hand.** When a bone with role `BONE_WEAPON` has parent `R Hand` (`name == 14`) and the posed animation pulls it farther than `max(1.5 * |bind|, 10.0)` units from the hand (as `ANIMATION_STRIKE` does across all 36 human bodies, up to 62.0 units), `people_hold()` anchors its drawn origin at `R Hand` transformed by the bone's bind offset `b.at`. `held_weapon_stays_in_the_hand_during_strike` in `playcheck/tests/bodies.rs`.

**19.22 Gloves.** The header of a models file names, for up to six weapons, the part for the right hand and the part for the left one (`format/model.md`, `model_worn()`). `people_hold()` puts each at its bone (`name` 14 and 10), so nothing has to be anchored as in 19.21, and `hands_carry()` does the same with the arms before the own eyes (9.65). What the converter puts into such a part: `a_glove_fits_the_hand_that_it_is_for`, `the_engine_is_told_which_glove_is_for_which_hand`, `what_goes_around_a_hand_is_lifted_off_it` in `convert/src/things.rs`. `chain_words` counts two held parts (2.1, `chains_fit`).

**19.25 Point motion through solids.** TESTED (`converter/crates/corecheck/tests/ragdoll.rs`: `points_never_pass_walls_floors_or_closed_doors_in_random_rooms`, 10,000 falls across 200 random rooms with walls, corners, steps and solid boxes; disc rooms await `people.cpp` after D). Every point of a `Ragdoll` (`runtime/core/ragdoll.h`) moves only by `ball_room` and `ball_box`, from a place that was already clear, once per step after all stick-length and hinge corrections are applied to a proposed target. By induction from 5.1, no point passes a wall, floor or closed door.

**19.26 Clear start.** TESTED (`blocked_death_pose_starts_clear_along_skeleton`, incl. exact `PEOPLE_RAGDOLL_RADII` and child-larger-than-parent beside a wall; verified with purposeful break). An animation may leave a hand or limb inside a wall at death. `ragdoll_start` begins at `middle` (kept clear by 3.1) and sweeps `middle -> parent` with the child's own ball radius before sweeping `parent -> target`, so no ball (even larger than its parent) can start inside a solid. Any point that does not reach its animation pose starts where the ball stopped. `RagdollStick::length` is computed from the standing input `points[i].at`, never from the clamped positions. Tested with back, side and arm against a wall, in a corner, in a door frame, and with `people.cpp` / oversized-child radii beside a wall.

**19.27 Sticks against thin solids.** TESTED (`sticks_do_not_penetrate_thin_posts_rails_and_edges`, 300 drops over thin horizontal rails, vertical posts and sharp edges, checked independently via `f64` segment-vs-triangle/box tests). Points alone cannot stop a stick from straddling a post, rail or edge thinner than point spacing. A ray along each stick checks rooms and solid boxes; while falling a stick may intersect solids for at most three consecutive steps, and at rest for zero steps. *(Note: in reviewer's 660 hard-spot real-room falls, `L_SHOULDER -> L_ELBOW` stayed in a solid > 3 steps in `1` of `660` during fall in `ROOM10`; free at rest.)*

**19.28 Skin clearance at rest.** The thigh is rolled as the knee bends (`thigh_roll`; `a_thigh_is_rolled_as_its_knee_bends`): the points of a fall do not say how a leg is rolled. TESTED (`converter/crates/playcheck/tests/ragdoll.rs`: `head_against_wall_stays_clear_of_wall` and `drawn_skin_clearance_across_all_disc_rooms`). Reconstructs `Joint pose[ACTOR_BONES]` from ragdoll points using monotonically non-increasing `PEOPLE_RAGDOLL_RADII` (`HIPS/SPINE/CHEST/HEAD=8.5`, `SHOULDER/ELBOW/HAND=5.5`, `HIP=6.0`, `KNEE/FOOT=5.5`), shifts `HEAD`, `L_HAND`, `R_HAND`, `L_FOOT` and `R_FOOT` to their bone-local centroids cached once in `float` at fall start (zero per-frame `double` skin walks), flattens tilted boot toes/heels (`|toe_w[2]| > 0.5f`) and virtual shin-weighted boots (`seen[3]` yaw) onto the horizontal plane, and measures local bone-to-skin clearance across all 11 rooms of `FNVPS2_FILES` side by side with D1 (`total=21, seen=21, dropped=0` after the camera rotation; `r_rest=9, r_fallback=12, r_worst_wall=7.75, r_worst_floor=5.17, r_over6=1` vs D1 `d1_worst=53.29, d1_over6=6`; the single over-6 case is `v=268` of `917` on `ROOM04 who=0x1b8 spawn`, `14.10` u from `L_KNEE`, logged `open` in `docs/bugs.md`). Note: rigid bell skirts wider than `HIPS` radius (such as `kilnlight::clay::ANSA`) can exceed 6 units when flat.

**19.29 Settling time and zero work at rest.** TESTED (`settles_within_8s_without_trembling_and_stops_working`, `speeds_settle_calmly_and_level_floor_rests_within_4s`, `seated_pose_falls_with_head_under_60`, `points_never_pass_walls_floors_or_closed_doors_in_random_rooms`, `real_rooms_standing_and_wall_falls_meet_q12`, `real_rooms_660_diagnostic`). Within 8 s at most (<= 4 s on level floor), `ragdoll_rests` becomes true and remains true; a valid rest (`ragdoll_good(r)`) has at least three active points touching a solid (it must lie on something, not stop in mid-air), does not stay upright (`|HEAD.z - HIPS.z| <= 30`, `|CHEST.z - HIPS.z| <= 25`), and obeys 19.27 and 19.30. Inertial velocity is kept separate from contact friction, hinge limits and escape shifts so bodies settle calmly (`flat t=2s p90=24.1 u/s <= 30 u/s`) without extra global air damping; `ragdoll_step` performs zero movement or work thereafter. Any body failing these checks at timeout falls back to D1 (`r.resting = 1; r.active = 0;`); any active point moving `> 60 u/s` resets `calm_time`, and after `4 s` staying `> 60 u/s` continuously for `1.0 s` (`60` substeps) gives up immediately to D1 by `5 s` (non-trembling falls keep the `8 s` budget; harmonic oscillation reset logged `open` in `docs/bugs.md`). Per point 27.4 of the review, random synthetic rooms (`100` x `100`) require `<= 5/100` overall and `<= 10/100` per room (`r2`: `334/10,000 = 3.34%`, max room `10/100`), while real `FNVPS2_FILES` disc rooms require `0` `begin_in_solid`, `DIAG 660 <= 33` (`25/660 = 3.79%`, `bis=0`), and `Q12 45 <= 3` (`3/45 = 6.67%`, `bis=0`).

**19.30 Stick lengths and joint limits at rest.** TESTED (`rest_pose_keeps_stick_lengths_and_hinge_limits`, `hip_flexion_stays_under_130_degrees`, `settles_within_8s_without_trembling_and_stops_working`, `points_never_pass_walls_floors_or_closed_doors_in_random_rooms` for all 100/100 falls per room). For every resting body with `ragdoll_good(r)`, every structural stick is within 5 % of its rest length, no two active points collapse closer than 2 units (anti-collapse minimums clamped to `0.75 * rest_chain` for shorter rigs), knees (`<= 15 deg` internal gate under the `20 deg` test bar) and elbows do not bend backward (hyperextend past straight), and hip flexion stays within `130 deg` (Rodrigues rigid `(KNEE, FOOT)` leg-swing inside the zero-energy `bias` block). Any failure at `RAGDOLL_MAX_TIME` falls back to D1.

**19.31 Visual only.** TESTED on PC (`ragdoll_activates_on_death_and_moves_drawn_pose_not_d1_bones`, `twenty_eight_lists_keep_same_digest_on_and_off`: all 14 `tools/*.errands` lists in both eyes and behind views = 28/28 match **picture by picture** at `29.97/s` on `FNVPS2_FILES` with ragdolls ON vs OFF; PCSX2 check pending slot). Nothing of a ragdoll enters `story::State` or saved files, `people_bones()` / `strike.cpp` still hit dead actors where D1 places them (see 11.14), and it draws no randomness from `g.story.random()`. Everything sits behind one visual switch (`People::ragdoll_off`, default ON).

**19.32 Concurrency, fallbacks and hip tether.** TESTED (`corecheck/tests/ragdoll.rs`: `hips_stay_within_40_units`, `falling_off_floor_end_falls_back_to_d1`, `points_never_pass_walls_floors_or_closed_doors_in_random_rooms`; `playcheck/tests/ragdoll.rs`: `max_one_falling_and_second_uses_d1`, `fallbacks_for_pre_dead_loaded_save_and_unloaded_ground`, `fallback_blends_smoothly_when_seen_and_snaps_when_unseen`, `seated_death_with_ragdoll_leaves_chair_head_under_60`, `corpse_shots_do_not_starve_death_push_queue`, `non_ragdoll_hits_do_not_steal_death_push_slot`). At most one body falls at a time (`996 B`, no heap); concurrent deaths use D1 immediately without disturbing the active fall. No unbounded `escape` search runs: a step-0 stick crossing or > 3 consecutive bad stick steps triggers D1 fallback in the same picture; hitting sticks use linear `[start, next]` rollback (<= 5 cached `stick_hit` checks each), at most 2 `LocalSolids`-only single-endpoint normal/up-perp nudges per substep across the whole body, and <= 2 monotonic revert-to-`start` closure passes when an endpoint moved. Keeping `8+2` solver rounds, mean cost for `1` falling + `8` resting corpses on EE must stay `<= 2.0 ms` with `0` extra late pictures. Up to eight resting corpses cache their reconstructed `PackedJoint[ACTOR_BONES]` pose once (`8 * 40 * 14 = 4,480 B`, plus `CorpseData[3]`; static R delta vs `next` `+40.76 KiB`, `3×16 = 48 KiB <= 50 KiB`). `people_push_death()` ignores pushes for the player, missing walkers, `w.waits`, `w.creature`, seated walkers (`w.sits != 0`), and anyone who already has a ragdoll/corpse (or already queued one this step), and `people_step()` drains the queue at the end of every step. Where no ground is loaded (`!g.room || w.waits`), after loading a save, for actors already dead on arrival, for non-fitting creatures (`w.creature`), when a body fails 19.27/19.29/19.30 at timeout, or when hips drop more than `128` units below `anchor[2]`, `!ragdoll_good(r)` signals D1 fallback. Unseen fallbacks switch to D1 immediately while seen fallbacks blend smoothly from the ragdoll pose into D1 over `0.6 s` (`>= 0.5 s`). Seated one-shot kills (`w.sits == 1`; beds `w.sits == 2` stay D1) leave the chair cleanly via D's rise + `off_chair()`. The hips stay within 40 units horizontally of the story anchor position, and `people_show()` widens frustum `reach` by `RAGDOLL_HIP_LIMIT + 40` so corpses never cull early.

**19.33 One closed skin.** TESTED (`layers_become_one_closed_skin_with_what_lies_on_it_painted` in `actor/src/wrap.rs`; with the game `everybody_outdoors_wears_a_closed_skin` in `actor/tests/people.rs`). The surface is taken
from a grid of cells of 0.75 units around everything that somebody wears, so it is closed by the way it is made, and meshopt joins only points of a closed surface. Counted are, after the last
reduction, the pieces of each part and the edges that have not as many triangles on the one side as on the other. *Not promised:* the head, its hair and what closes the neck stay the game's own surfaces and are open.

**19.34 Standing-pose strength decay (B3 / B4).** Behind `RAGDOLL_STRENGTH_ON` (default `true` in `next`; `RAGDOLL_B4_ON = true` selects B4 over B3), `ragdoll_start` captures 7 standing-pose rest lengths and two foot anchors (B3: `1,048 B`), plus for B4 (`+44 B` per `Ragdoll`, total `1,092 B <= 2,048 B`): 5 one-sided minimum-distance sticks (`CHEST-L/R_KNEE`, `HEAD-L/R_FOOT`, `HEAD-HIPS`, grounded in `docs/spec-notes/ragdoll.md`) and 4 lie-long pull lengths (`90%` standing). At start B4 applies horizontal velocity growing linearly with height above feet (`155 u/s` at head for standard shots, scaled up to `1.55x` for shotgun/blast, never opposing running); legs/feet hold until trunk leans `>= 35°` or `0.50 s` max; once `chest < 40`, a weak `0.50 s` pull encourages lying long; past `0.65 s` against a vertical wall leg/foot friction relaxes so boots slide out; rest checks chest-thigh angle `>= 81°` and non-hip/shoulder height `<= 30`. Laws `19.25–19.33` stay untouched and digests remain bit-identical ON and OFF. Tests: `b3_strength_delays_fall_matches_target_and_keeps_laws`, `b4_topples_stretches_and_respects_skeleton_bounds`, `b3_strength_keeps_digests_and_settles_cleanly`.

**19.35 Two simultaneous falling bodies.** `RAGDOLL_SLOTS = 2` (`RAGDOLL_MAX_ACTIVE = 2`). Each falling slot gets its own `RAGDOLL_FRAME_STEPS = 2` substeps per `1/30 s` picture (`4` max total per picture), and starting a second body defers only its own first step without starving the first. A third concurrent death takes D1 immediately. Tests: `max_two_falling_and_third_uses_d1`, `two_falling_together_rest_same_time_as_alone`.

Broken on purpose, 24 breaks, some of them in two or three rounds: a test failed for 9 at once, 8 were noticed by nothing and 7 did not build. The tests now ask for more (who is
silent while it is loud, a line that names an act for who sits, who lies, the player straight behind, a file whose last bytes are wrong), and 23 are noticed. Not noticed, and without
an effect: `acts_apply` without its first line, since `gesture_show` does not call it with nothing to show.

## 20. Locks and terminals
Tests: `storycheck/tests/small.rs` for the story, `gamedata/tests/lock.rs` against the source of NVForever, `a_lock_is_picked_or_not` in `playcheck/tests/menus` for the page, which 9.1 to 9.5
hold for as for every other; the errands of Kilnlight pick a lock and take what is behind it, so that 12.2 is tested with it; `tools/locks.errands` in the opening.

**20.1** `a_lock_opens_with_its_key_or_by_work`, `some_locks_have_only_a_key`. *Depends on:* who opens a door by script opens both sides (13.5); all three ways go through one function, `Story::lock`.

**20.2, 20.3** The player of the test turns at random in two rounds of three, and in the third goes to the place. What is broken is counted beside what the bag holds.

**20.4** The press that opened the page is still held for a second in every round. The page is not saved (12.11): one who saves has left it.

**20.4, 20.3** `nobody_saves_while_a_lock_is_picked` goes with 12.11.

**20.6** `a_terminal_does_what_it_says`. An entry's script may have variables of its own; they lie behind those of all others and are not cleared between two presses.

**20.7** `locked_terminals_require_science_and_bypass_rules`. Intercepted in `menus_activate` (`runtime/play/menu_hack.cpp`) and `look.cpp`; `Story::ordinary_use` and `Story::shut` also honour `story::OPEN` and an owned `p.key` on terminals (including `lock == 255` and low `SCIENCE`), while leaving unhacked keyless terminal behaviour (`law 20.6`) intact. Verified on `0010872F`, `0011A30A`, and unlocked `0016AC92` in `STORY.DAT`.

**20.8** `hack_likeness_brackets_and_circle_reset`. Original word pools in `.rodata` (no game text), NVForever word-count scaling, deterministic xorshift32 seeding by terminal FormID, positional likeness, 2..=3 bracket pairs (1/5 replenish, else dud removal), and clean `CIRCLE` exit resetting attempts. Layout bounds checked under laws 9.10, 9.16, and 9.19 (`Page::Hack` in `random_presses` and `a_hurried_press_does_nothing_to_the_page_that_comes`).

**20.9** `hack_lockout_and_save_persistence`. Uses existing `story::OPEN` (`16`) and previously unused bit `story::HACK_LOCKED` (`32768`, `0x8000`) in `PlacedNow::flags` (0 new save bytes, `SAVE_VERSION = 10`). `save_can` blocks saving mid-hack (matching `Page::LOCK`). `play_digest` masks out both `OPEN` and `HACK_LOCKED` (`play.cpp:1006`), keeping all 32 `tools/*.errands` digests unchanged.

Broken on purpose in 20 ways (the key, both sides, the skill, the place, the pins, what is held, leaving, the terminal, the experience, saving). 18 were noticed at once. Two were not:
who kept the button down after a pin had broken lost the next one with it, and one could save on the page. Both have a test since, which notices them.

## 21. What the character's numbers do
The table of all choices is in `docs/town.md`.

**21.1** `ten_thousand_numbers_are_changed_as_nvforevers` for one number, `ten_thousand_hits_and_shots_are_as_nvforevers` for where in a hit and in a shot it counts. Perks that change one
number are taken in the order of their records, NVForever takes the newest first: that makes a difference only where one multiplies and another adds, which no two traits do.

**21.2** `ten_thousand_aids_heal_as_nvforevers`: what an aid heals in all, for the pages and the quick key. When it comes: 21.12.

**21.3** `quick_hands_load_draw_and_shoot_faster`, by counting pictures. Other people load as before: NVForever gives them no rate either.

**21.4** `a_level_brings_as_many_points_as_nvforevers`.

**21.5** `a_choice_says_what_it_does_here`, `a_page_says_what_works`, `nobodys_skill_is_not_offered`. Whose hits and shots a perk counts for: `a_perk_counts_for_whom_it_should`, `a_perk_makes_blows_come_faster`, `a_perk_for_what_is_thrown`.

**21.7** `every_second_level_brings_a_choice`, also over a saved game; `a_perk_of_a_new_level_is_chosen` for the page: one press alone takes none, later is allowed, and the page is not offered when it would be empty.
`an_attribute_grows_by_one` for the perk that gives a point to the attributes.

**21.8, 21.9** `offered_is_what_nvforever_offers` (gamedata, with the player's game): for 1,000 players by chance, levels 1 to 8, the same list as NVForever's; and 40 numbers for each second one of them, with a weapon
and against somebody of the opening, are what NVForever's perks make of them, traits and ranks included. `a_rank_takes_the_place_of_the_one_before`, `a_perk_against_one_kind_of_creature`.
Its first run compared not one number, and said nothing: a condition of the test was never met. So it now counts how often each point changed something, and fails below 20.

**21.10** `a_perk_sets_its_stage_once`.

**21.11** As NVForever's `revision.rs`: the script of 001164A3 (its unit is SCPT 001164A4) takes away level, experience, attributes, skills, perks and traits before
it asks. The converter leaves these calls out, in this script only (`REVISED` in `gamedata/src/story/code.rs`), and makes `AddSPECIALPoints 0` of its
`SetSPECIALPoints`: the attributes open with what there is and as many points as that is, and the skills are asked for once, not twice.
`the_revision_keeps_what_there_is`; `tools/revision.errands` walks there.

**21.12, 21.14, 21.16** `ten_thousand_aids_work_as_nvforevers` (gamedata, `story/aids.rs`): records of our own, read by NVForever's reader and turned into a story by our converter. Aids of one to four parts
by chance, also twice and together, waits from a part of a second to twenty, wounds in between; after every step every value of the player is NVForever's. `an_aid_gives_at_once_by_the_second_or_for_a_while`,
`the_same_again_works_longer_not_stronger`, `no_more_is_taken_and_given_back_than_there_is` (storycheck, `aids.rs`) say the same in numbers that one can check by hand.
*Different on purpose:* a part whose condition does not hold when it is taken is left out; NVForever keeps it and asks again every second. The conditions of the opening's aids ask how one plays and for perks. Neither
changes while a thing works, but for a perk chosen within these seconds. *Not there:* radiation, hunger, thirst and sleep: the converter leaves out what changes only them.

**21.13** `time_is_the_time_of_play`: the time is counted in parts of the clock (1/8192 s), which stands while `halted()`, and `play_step` does nothing at all while the player travels.

**21.15** `a_thousand_orders_leave_nothing_behind`: what is lent is no number that is added and taken away again; it is the sum of what works, made anew whenever it is asked for (`Story::lent`). So nothing can be left over.
`what_is_lent_is_not_ones_own`: the health that one has without wounds, the points of a new level and `GetPermanentActorValue` follow one's own attributes, as in NVForever.

**21.17** `what_works_goes_on_from_a_save`, `what_finds_no_room_is_not_taken`; `what_works_goes_on_from_the_card` (playcheck) with whole saves of a game that is played. A save of the version before is refused with the word for a damaged one:
`the_right_card_and_the_right_word`.

**21.18** `a_page_is_told_what_an_aid_would_do_now` for the numbers, and they are NVForever's for its own page in `ten_thousand_aids_work_as_nvforevers`; `the_pages_say_what_works_and_for_how_long` (playcheck) reads both pages.
*Different on purpose:* what a record lends for no time at all is on the page there and not here, for nobody would have it.

**21.19** `ten_thousand_aids_work_as_nvforevers`: a third of its aids can be needed, with a chance of their own each time or with a count of how often they were taken. After each, the chance is NVForever's; each has dice of
its own, so ours are laid as theirs fell; then every value agrees, through waits, more of the same, wounds and cures. `who_takes_much_comes_to_need_it` throws our own dice 4,000 times for each number of times that it was
taken before, and `what_is_missing_waits_until_nothing_works` says in numbers that one can check by hand when it is missing, when not, and that a cure leaves nothing.
With the player's game `the_openings_aids_work_as_nvforevers` asks the same of its 65 aids, and cures by the stage of 000CE959 to which the doctor's line leads.
*Different on purpose:* the count forgets after 18 hours of play instead of 30, for the time is kept in 16 bits.

**21.20** `what_a_task_needs_stays`: with one such thing and with twenty, on the bag's page and at a chest, one and all; what is carried and what the chest holds are the same afterwards, the page says why, and the weight stays that of the rest.
A dealer never offers it, for `sold_as` has no trade in it. With the player's game `what_a_task_needs_stays_on_the_disc` asks each marked thing of the disc, and the converter's test of the opening that exactly those are marked which NVForever's
reader calls so, and that no recipe but one of the tutorial takes one. *Not done:* a script of the whole game can mark a thing or free it again (`SetQuestObject`); no script of the opening does, and the mark is the disc's, not the save's.

**21.21** `who_carries_too_much_walks`, with 60 and 25 pictures a second: just below, half above and one above what one can carry; upright, crouched (0.57 of it, as of running), and with the stick a little, which is walking already and is not slowed.
`the_book_says_what_is_too_much` for the bag, a chest and the character's page. The rule is NVForever's `World::encumbrance` (the whole part of the weight against 150 and 10 for each point of strength, from the settings), and like there it is looked at
twice a second. Jumping stays, as there. The original also refuses the fast way over the map to who carries too much; there is no fast way here yet. Nothing is saved: a loaded game weighs anew. *Different:* running is 230 units a second here and 344
there, so walking is less of a change.

**21.22** `a_fall_is_as_deep_as_from_its_highest_point`: 4,000 falls, with and without a jump at the beginning, in pictures of 1/60 to 1/10 s, within 1 unit. `a_fall_costs_what_it_does_in_the_game`: three falls that NVForever measured (695.6, 1495.4 and
2995.3 units: 46.7, 1858.6 and 9419.6 health) within 1 in 100; its `falls.rs` belongs to its own engine and cannot be called from a test. `who_falls_deep_is_hurt`: the player and a rat, just below 600 and above, put there by the story, dead by it and
back. The three numbers are settings (`FALL_FROM` on); a file made before has none, and then they are NVForever's usual ones, so older files go on. Where one can fall so deep on this disc: `playcheck traps` says it for each room. In the 11 rooms nowhere,
277 at most; in the land within 20,000 units of the town from 2,674 of 331,631 places, 1,514 at most, which nobody survives. The leg that is hurt as well: 21.25. *Not there:* the sound of a hard landing, which is not on the disc.

**21.23** `a_hit_takes_from_the_part_that_it_meets`: a rat's eight bones, twice each, with a weapon that hurts limbs half as much again; the part under whose skin the bone lies loses what the sum says, within 1 in 100, and no other one anything.
`a_line_finds_the_part` for lines from outside; `where_the_player_is_hit_says_what_is_hurt` for 21.26. The sum is NVForever's `limb_damage` (`combat-rules.md` 12); shares and names come from the body data of the game, by the table (`format/aim.md`).
`whoever_cuts_off_is_told_of_each_hit`: `limb_after` in `limbs.cpp` is called once for each hit on a person, dead or alive, when health and limb are worked out and whoever died is falling already, and for each person that a blast reaches: who, by whom, with
what, bone, part, limb, whether it was broken before, harm, the health that there was, where, and the way of the hit. Nothing is cut off yet; that is the place for it.

**21.24** `a_broken_limb_does_what_it_does`, `who_has_broken_legs_is_slower`, `a_broken_arm_lets_the_weapon_go` (it stays among the belongings of who dies, and is a weapon again for who takes it), `a_broken_trunk_makes_every_hit_stagger`. The numbers are
the game's settings, and where it has none NVForever's (`crippled-limbs.md`). *Not there:* the frenzy of machines and insects with a broken sensor, and leaps, which nobody makes here; the ringing in the ears of a hurt head; the limp.

**21.25** `blasts_and_falls_go_into_the_legs`, and where they happen `a_burst_and_a_deep_fall_hurt_legs`. As NVForever measured it: in points of condition, not in shares of health.

**21.27** `the_page_of_the_limbs_heals` (playcheck) with a medicine that heals a limb and one that mends all of them. `a_script_that_mends_all_limbs_is_a_dose` (gamedata), and `the_openings_aids_work_as_nvforevers` with broken limbs. The doctor's bag has two
parts: one for the hard way of playing, which is not here, and a script, which gives all six back; the converter makes a dose of a script that does nothing but that. The town's doctor needed nothing: the stage that heals calls `ResetHealth`, which makes all
limbs whole, too, as there. Sleep heals them, too (28.6).

**21.28** `limbs_are_kept`, `a_full_table_leaves_room_for_scripts`, `the_page_of_aimed_fire_holds_whatever_comes`. No new byte in the save: the player's are among the player's own numbers, others' among the values that changed. When all 96 places are taken, a limb of
somebody dead is forgotten first, then the one that is hurt least.

**21.29** `without_the_table_nothing_breaks`, and `who_never_presses_it_plays_the_same_game` (23.1).
Laws 21.23 to 21.29 broken on purpose in 22 ways: the part's own factor counts for the limb, the player feels all of it, the weapon's factor, no weapon falls, the player's falls, no stagger, a stagger always, left for right,
blasts, falls, people and the player with broken legs run as before, nothing is said, nobody is told of a hit on the dead or of a blast, it breaks without the table, medicine for one goes to all, the bag for one, limbs take
every place, the living go first, a script's value is forgotten, a head sees as before. Four were not noticed at first (falls and blasts where they happen, the player's weapon, two places for one speed); all are now.

**21.30** **Killing hit or corpse only** (`runtime/play/sever.cpp`, `dismemberment.md` §4.2): a living actor never loses a part except by the hit that takes health to `<= 0`. A corpse hit uses the same odds with `corpse = true` (counted as crippled). A part already gone is never rolled again and stump hits do nothing more.

**21.31** **Odds match NVForever** (`gamedata/tests/dismember_parity.rs`, 10,000 rolls against `fnv_combat::dismember::chances/decide`): overkill does not change odds; `sole_abs_torso = !severable && explodable && sole_part && location == 0 && absolute`; with Bloody Mess, `gone = severable ? 100 : (sole_abs_torso ? max(explode_pct, (crippled || corpse) ? 80 : 20) : ((crippled || corpse) ? 80 : 20))`; without it, `severable ? 75 : (sole_abs_torso ? explode_pct : 0)`; `OnHit::Neither` scales `gone` by `0.5` with Bloody Mess or `0` otherwise; `sever_pct = !severable ? 0 : (!explodable ? 100 : (Normal ? 30 : (DismemberOnly ? 100 : 0)))`; without Bloody Mess and disallowed by `OnHit`, `(0, 0)`; clamped `gone in [0, 100]`, one roll `r = roll * 100` (`< explode` bursts, `< explode + sever` cuts).

**21.32** **Shared actor value and torso explosion**: losing a part removes every severable/explodable part sharing its actor value (only explodable ones burst). Exploding `Torso` (`loc 0`) marks only `{0, 1, 3, 5, 7, 10}` gone (`bit 6` `whole_from_torso` set); `{2, 4, 6, 8, 9, 11..14}` must return `0`. The whole torso-exploded body is hidden while collision and looting stay.

**21.33** **Single model and `ActorBatch::zero`**: no second `.DAT` model. `ActorBatch::zero` encodes `bits 0..=2` part (`0` body / `BP_TORSOSECTION_X`, `1` torso, `2` head, `3` L_arm, `4` R_arm, `5` L_leg, `6` R_leg), `bit 3` torso cap (drawn only when part gone), `bit 4` piece cap (drawn only on `SeverPiece`), `bits 5..=31 == 0`. `actor_check()` enforces `part <= 6` and `bits 5..=31 == 0`. Hats, glasses, and hair follow `HEAD`.

**21.34** **The piece that flies**: there is at most one `SeverPiece` (`<= 160 B`). It moves with `ball_room`/`ball_box` and needs neither three contacts to rest nor the tether of `40 u`. A head is 1 ball (`r = 8.5`) with a turn `q` and a spin `omega`; an arm or a leg is 3 points (`r = 5.5`) and 2 sticks, with the turn of the cut `q_cut`. It sleeps at `calm_time >= 0.75 s` or `age >= 5.0 s`. `Scene::sever` is drawn after `Scene::actors`. Of its owner's file it takes every batch of its part except the cap of the body. The owner leaves out exactly these, so the piece writes its corners into the owner's packets of this picture, and nothing else is set aside for it. `chain_words()` counts each batch once and, for the piece, its own light and a change of texture for each batch that had none.

**21.35** **Gameplay, scripts, and `OnDeath` ordering**: gone parts clear their bits in `AimEnemy::skin` (and zero `chance`), `L_ARM`/`R_ARM` loss drops held weapon (skipped if already transferred on death), and `HEAD` loss removes worn head/hair/hat accessories where distinguishable from upper-body armour. `sever_hit()` updates `PersonNow::zero[0..1]` synchronously before `OnDeath` runs. `IsLimbGone a [b]` returns `1` if any `loc in a..=b` is gone (`a > b` returns `0`, `w6d6_41`). `GetKillingBlowLimb` returns `-1..14` (`0` for non-person per law 22.1; `-1` if unknown/old save/alive).

**21.36** **Persistence with zero new bytes**: `PersonNow::zero[0]` stores bits `0..=5` gone mask and bit `6` `whole_from_torso`; `PersonNow::zero[1]` stores killing blow limb in `bits 0..=3` (`0` = `-1` unknown/old save, `1..=15` = `loc 0..=14`) and reserves `bits 4..=7` (4 bits) for auxiliary flags. `story::State` size and `SAVE_VERSION = 9` stay unchanged; `ResurrectActor` / `rise()` clears `zero[0..1]`.

**21.37** **Digest invariance**: compared once with the program from before; the random numbers of severing are its own, so where nobody loses a part nothing else moves.

**21.38** **Weapon wear perk (`POINT_ITEM_DMG = 68`)**: `Story::shot_costs(weapon, rounds)` applies the player's `POINT_ITEM_DMG` odds (clamped `>= 0`) to weapon wear for shots and blows, matching NVForever; armour wear is unchanged. Test: `perk_changes_weapon_wear`.

**21.39** **Attacker DT perk (`POINT_THRESHOLD_ATK = 58`)**: on player weapon hits (`strike.cpp`) and blasts (`blast.cpp`), `Odds::cut` reads `odds(POINT_THRESHOLD_ATK, weapon, target).plus` (`changed(0, c)`) and subtracts positive values from the target's DT in `hurt_by` and `blast_hurt`, floored at `0`. Test: `attacker_dt_perk_subtracts_threshold_to_zero`.

**21.40** **Light item weight perk (`POINT_LIGHT_ITEM = 55`)**: when the player holds `POINT_LIGHT_ITEM` (`odds.plus > 0`), `Story::carried(player)` halves per-unit weights `<= 2.0` (matching NVForever defaults `fPackRatThreshold = 2.0`, `fPackRatModifier = 0.5`); `weight_of()` display, prices, and non-player containers stay unchanged. Test: `light_items_perk_halves_light_weight_in_carried`.

**21.41** **Enemy HP and DT readout (`POINT_SEE_HEALTH = 47`)**: when the player holds `POINT_SEE_HEALTH` (`odds.plus > 0`), `play.cpp` populates `Hud::hit_anatomy`, `hit_hp`, and `hit_dt` from `s.protection(bar_who, ...)` and `draw_hit` prints `"HP:<h> DT:<dt>"` (health rounded whole, DT to 2 decimals) below the hit bar, shifting hint 3 and passing subtitles clear of it. Test: `see_enemy_health_draws_hp_and_dt_under_bar`.

**21.42** **Honest unsupported perk notes**: `use_here(const Story &, Form)` states plainly in our own English (`<= 80` chars) what does not work in 0.1.0 for radiation (`pt=44`), skill books (`pt=11`), spent casings (`pt=57`), and perks `00165180`, `00031DE3`, `00031DAA` whose stages are empty or only write unread globals. Test: `unsupported_perk_pages_state_honestly`.

A perk that takes more off a hit than there was would make NVForever's hit heal; here a hit does nothing then. No perk of the game does that.

Broken on purpose in 28 ways (doses, skills, lists, sums, points of a level, each place where a perk counts, loading, drawing, both pages). All were noticed; three had to be written again, because they did not build at first.

Laws 21.12 to 21.19 broken on purpose in 20 ways (longer and stronger, harm and skill, the last part of a second, what there is to take, the dead, room, conditions, one's own values, the dice, the count, holding back, the cure, both pages,
the notice, the clock). 17 were noticed at once. One did not build and was written again; two were not noticed: that nothing heals the dead was seen only by the comparison with NVForever, and that the count holds nothing back by nobody.
Both have a test of their own now, and all 20 are noticed.

Law 21.20 broken on purpose in 4 ways: the bag throws it away, the chest takes it, a dealer buys it, it weighs something. All four were noticed.

Law 21.21 broken on purpose in 5 ways: what is over by less than one counts, nobody is slowed, it is said each time, who walks anyway is slowed too, the book is silent. All five were noticed.

Law 21.22 broken on purpose in 6 ways: from where one left the ground instead of the highest point, who was put there is not spared, it is told twice, only the player, less than the setting hurts, linear. All six were noticed.

## 22. What a script can call
`runtime/story/run.cpp`, `call`. Tests: `converter/crates/storycheck/tests/functions/`, where `calls.rs` says on whom and with what each function is called. A test counts them against `functions.def`, so that a new function without its lines fails.

**22.1** A call that names something of the wrong kind, nothing, or what is not on this disc, or is made on it, changes not one byte of the state, asks the engine for nothing and answers 0. An argument that may be left out, and names nobody, is as if it had been. Exceptions stand in `RIGHTLY` in `wrong.rs`, each with its reason: `what_is_of_the_wrong_kind_changes_nothing`.

**22.2** Whatever the arguments, a call ends: `a_list_that_holds_itself_has_an_end`, `nothing_but_nonsense`.

**22.3** A number is held to 32 bits, what is no number is 0, and -0 is 0, before it gets anywhere: so the state, and with it a save, holds only numbers that one can count on with: `numbers_at_the_borders`.

**22.4** Called rightly, a function does what NVForever's does, a statement answers 0, and where we have less, the line of the function says so: `every_function_does_what_it_should`, `what_does_nothing_does_nothing`. For the functions that change a value, all 77 values of the player and of somebody else are compared with the player's own game, 72 calls by chance on each: `values_change_as_nvforevers`. What still differs stands there with its reason: rads and the three of hardcore, which grow by damage there; the ends 1 to 10 and 0 to 100 of the player's own numbers, and 0 of what the player has for aimed fire, which a script sees here too; and that we do not keep apart what damage took from others.

The code was broken on purpose 30 times, three ways in each of ten functions drawn with the seed 20261224 (`GetCurrentTime`, `Look`, `RewardXP`, `SetUnconscious`, `SetAngle`, `GetQuestFailed`, `AddScriptPackage`, `GetStageDone`, `GetInFaction`, `Abs`): 27 were noticed at the first try. Not noticed: that nobody is told of a `SetAngle`, that a plan which `AddScriptPackage` ordered is not chosen at once, and that a plan ordered once more counts as done already. The rows of these two functions ask for that now, and all three are noticed.

**22.5** A program ends as in NVForever's interpreter: every variable, own, of somebody else or of all, is the same afterwards, whatever sums, conditions, jumps and calls stood in it. Where the two still differ, it is because of three things only: our numbers are single, whole ones above 2^24 are rounded, and all end at 32 bits. The test says so of each program by running it by NVForever's rules with our numbers, which must come to exactly what our engine came to: `converter/crates/gamedata/tests/programs.rs`, 4,000 programs in `cargo test`, 100,000 in `check.py full`. Broken on purpose: the sign of a remainder (found in 16 ms, made small to 7 operations in 5 ms more), a jump taken also by numbers below 0 (1 ms, 9 ms, 7 operations) and a jump on that is not taken when it is short (1 ms, 9 ms, 8 operations).

## 23. Aimed fire
`runtime/play/aimed.h`, `format/aim.md`. The world stands while one chooses, and the shots leave one after another.

**23.3** `ten_thousand_aimed_shots_are_as_nvforevers`, `a_thousand_queues_are_as_nvforevers`, and `ten_thousand_hits_and_shots_are_as_nvforevers` with a third of the hits aimed.
Two differences are meant. NVForever gives an automatic weapon without a rate of its own the shortest burst; ours goes by how often it shoots; the game has none.
And its queue may count on loading in between, which ours does not do. Ours on purpose, too: the number is kept from the choice to the shot, where NVForever asks again.

All others are in `playcheck/tests/aimed.rs`, in the yard of Kilnlight with its three rats. The states are those of `proofs/tla/Aim.tla` (`proofs.md`); each of its rules has a test:
"looks again before it opens" and "drawing has an end" `it_opens_only_with_somebody_there`; "a shot waits for so long only" `a_shot_that_cannot_leave_is_dropped`; "who is gone is left out"
`shots_hit_as_often_as_was_shown_and_whom_was_meant`; "points are asked again" `points_are_asked_again_when_a_shot_begins`; "rounds are counted by what one takes"
`a_weapon_that_takes_two_rounds_is_counted_so`; "nothing queued, nothing plays" `nothing_changes_while_one_chooses`; "another weapon", "a box", "all is given back"
`whatever_happens_ends_it_at_once`. **23.1** `who_never_presses_it_plays_the_same_game`, the errands of Kilnlight and 18,000 pictures of any other buttons, beside a disc without the table.
**23.2, 23.4, 23.8** `shots_hit_as_often_..`: 91.66 % shown, 91.74 % came; and `a_miss_never_strikes_whom_it_was_meant_for` at arm's length. **23.6** `whatever_happens_..`, `it_is_over_in_time_..`,
`start_ends_it_and_pauses`. **23.7** `a_hidden_part_shows_nothing`, with low walls, by the test's own lines and skins. **23.9** `from_behind_it_is_the_same_fight`: only the byte of the view itself differs. The table may ask that the shots are seen from behind the player while they leave (`AimHeader::view`):
`the_camera_of_the_shots_changes_nothing`, under boards that hang before the camera: not one byte differs, it is from the eyes where the enemy is not seen from behind, asked once for each enemy, and of
3,438 pictures from behind 95.5 % show the point that is aimed at (the others while the view turns or somebody walks).
**23.11** `a_friend_is_never_hit`, `who_makes_peace_is_not_struck`. What flies off a thing that a miss sets off is not asked.
**23.12** `the_chosen_part_shines_and_no_other` asks who is drawn so; how bright, `a_part_that_is_picked_out_shines` in `corecheck/tests/light.rs`. The page itself: `the_page_of_aimed_fire_holds_whatever_comes`
**23.13** `a_shot_waits_for_who_is_hidden_and_says_so` ("a shut line is waited for so long only", "what does not leave is told"), `nothing_is_said_of_a_press_that_was_grey`.
**23.19** `vats_camera_frames_target_and_clamps_to_walls`: tests near (`120 u`), mid (`500 u`), and far (`1,500 u`) targets in both eyes and behind views, plus a wall between player and target; `the_page_looks_only_from_where_the_land_holds`, with the yard in squares. `framed_page` (`runtime/play/framed.cpp`) changes only the camera, easing by `smooth(open)` from `head_of` to `d_want = h * scale_y / (0.6 * SCREEN_HEIGHT)` clamped by `behind_free`, `land_sees` (`BALL_NEAR`), and `d - 40`. A piece of the land is all that is seen from inside *its* square; outside it things are missing, so the eye must stay inside.
**23.20** `vats_highlight_dims_scene_and_pulses_chosen_part`: inspects real `play_show` quads, actor `lit.tint`, and `pick_rgb` in `playcheck`. Emits a full-screen darkening quad (`0x2c000000`) before `menus_draw` (zero 2D scanline quads, eliminating foreground bleed and duplicate CPU posing), clamps the chosen actor's unchosen-body `lit.tint` to `[0.50, 1.0]`, and sets pulsing `Actor::pick_rgb` (`1..=224`, derived from `style_color(&style, STYLE_ACCENT)` and `g.noisy.vats_pulse`). `chain.cpp::actor()` draws at most one picked actor per frame in two hardware-Z passes (`a.lit.tint` for unchosen/mixed batches, `pick_tint = pick_rgb / 128` for pure-chosen batches via `w.ref` and mixed-batch chosen triangles via `cut.triangle`), bounded in `chain_words()` by `+CONSTANTS_WORDS + most_actor_batches * registers_words(1)`.
**23.21** `vats_events_emit_dedicated_cues` (`playcheck/tests/aimed.rs`) and `vats_cues_pack_into_everywhere_bank` (`bank`): `Cue::VATS = 80` (`VATS_ENTER..VATS_EXIT`) maps to `UIVATSEnter`, `UIVATSMove`, `UIVATSSelectTargetPart`/`UIVATSSelectTarget`, `UIVATSEnterFail`/`UIVATSInsufficientAP`, `UIVATSReady`, and `UIVATSExit` with `form = 0`, `weight = 8.0`, `most = 1`, `Where::Everywhere` inside existing `SOUNDS.DAT` (zero new disc root files, no `pack` edit). Watched in `runtime/play/noises.cpp` while `clicks()` skips `Page::AIM`.
in `tests/menus`, 3,000 sheets with any names and numbers (9.4). Broken on purpose: it does not wait; it waits for ever; each shot waits for itself; without a word; the dead are waited for; what R1 cannot is said. Each was noticed. The 30 lists with `aim:` before: 213 shots left, 69 did not (54 of them because the way was shut, 19.1 %). After: 183 left, 18 did not (0 because the way was shut); all 18 were meant for who had been killed by an earlier shot of the same queue.

**23.14** `a_blow_does_not_run_over_an_edge`, `a_blow_runs_up_to_them` (57.9 % told, 57.8 % came of 652 blows, 282 of them after a run) and `a_blow_over_a_rail_is_left_out` ("a shot waits for so long only"). NVForever puts the player beside them at once; here they run, for they
could otherwise pass a rail or a gap. **23.15** `a_throw_drawn_back_waits_for_a_new_press`, `what_is_thrown_leaves_the_hand_and_is_waited_for` and `a_spear_hits_as_often_as_was_shown`: who goes on walking is thrown at where they will be; who turns or stops in between is missed, and of the throws
that were to hit that is one in ten. **23.16** the first of these, with a fuse that ends in time and one that does not ("what flies is waited for so long only"). **23.17** `a_special_blow_costs_and_does_its_own`. The game's own special blows of bare hands (three moves
that one learns) are no numbers of a weapon and are not here, nor in NVForever. **23.18** `a_friend_is_never_hit`, `a_launcher_is_aimed_and_a_mine_is_not`. How
far a throw comes: `nobody_is_thrown_at_whom_it_does_not_reach`. Broken on purpose in 22 ways; three were not noticed at first: a blow at who has gone and a throw that is too short (a wall of the yard hid both), and the special
blow that fells nobody (any blow gives them a start; now the test asks for the longer one). With the converted game `playcheck`'s example `weapons` aims with each of the 36 weapons of the table in the raid: 415 rolls, 350 hits, 347.9 told; only the two mines are
refused, and nothing waits without end.

**23.22** `a_hit_is_held_and_the_last_one_for_longer`, `what_is_thrown_is_held_when_it_goes_off`; `what_is_shown_costs_the_player_nothing`; the rules V-16 and V-17 of the model. In the 30 lists with `aim:` the player lost 1.3 of health in each queue before hits were shown, and 2.2 when the hits that came meanwhile counted. How long a hit is shown belongs to the fight and not to the picture: it hangs on the queue, on who dies and on CIRCLE, never on whether a camera
found a place. **23.23, 23.24** `no_picture_is_seen_from_where_the_last_one_was`; `a_hit_is_seen_from_where_there_is_room`: from random places in the yard, in the yard cut into squares, with who falls as a person does and with what is cut off. Who falls only later: `the_hit_camera_follows_a_late_fall_without_a_jerk`. Walls by the test's own lines. The six places are tried two in a picture while one still sees the shot leave, for each asks where walls, bodies and skins are. **23.25** `the_camera_of_the_shots_changes_nothing`, `from_behind_it_is_the_same_fight`:
not one byte of the story's state differs, with boards that hang before the camera. **23.26** `nothing_is_written_over_the_shots`, by the rectangles that are drawn. In the one picture in which CROSS is pressed the page is still there. The strong lens itself: chapter 1, with `closer` up to 4 in all its tests.
Broken on purpose in 27 ways: a hit held longer; the last one as short as any; a kill in the middle short; CIRCLE does nothing; shots leave while one is shown; a throw held when it leaves, or not when it went off; as fast as the shots; the next one late; only the film holds; what hits the player
meanwhile counts; beyond the square, for a hit, for the page and for its first steps; the camera of the picture before; no room at the sides, or behind; somebody in the camera; nobody asks whether one sees it; no lens, for a hit and for the page; too small; the fallen out of the picture; words over it; notes that run on; the weapon before it; a part let through
as safe as with less lens. The last one no test noticed at first; `a_part_that_is_let_through_is_safe_whole` does.

Broken on purpose, and a test failed for each of 28: each of the ten rules of the model; a roll in every picture; nine tenths of the number shown; what is dropped costs; what leaves costs
nothing; the head turned while one chooses; every line free; a miss that may strike; the wrong part; whom one sees from the camera behind; friends not spared; a page or a seat that ends nothing;
parts of the table not counted; the part shines on while the shots play, the next one shines, everybody shines; a shot begins at the camera behind; that camera without asking whether anything is seen from it. A miss that may strike was noticed only by luck until it got its own test.

## 24. Feedback in a fight, and an end
`runtime/play/{strike,blast,weapon,menu_draw}.cpp`.

**24.1** When the player is hit from a known source, the red edge of `draw_hud` is strongest on the side the blow came from (ahead = top, behind = bottom, left = left, right = right) and weak (20 %) on the other sides, rotated by `hud.yaw` as the player turns. Harm without a source shows all four edges equally. Test: `hurt_edge_follows_the_direction_of_the_blow`.

**24.2** Priority for the target bar at `LABEL`: (1) whom VATS shoots at (`aiming_whom`); (2) the held lock (`lock.who`, updating name and bar in the exact same picture as a lock transition); (3) with a weapon drawn, a living enemy (`aiming_alive`, never friends or passers-by) under the cross with a free line (checked via `free_way`, at most one ray every 0.1 s, and at once when the nearest enemy changes; display-only, never touching `Battle::rays` or `play_digest`); (4) the last person hit by the player for what remains of 3 s (or 1 s empty when dead, unless another living enemy comes under the cross). What CROSS can do (`labelled`) takes priority over the bar. Tests: `hit_bar_yields_to_cross_prompt_and_empties_when_dead`, `hit_target_only_tracks_player_hits_and_times_out`, `enemy_under_cross_bar_priority_throttle_and_lock_switch`.

**24.3** A broken limb (`<Limb> broken` using `menu::limb_name`, e.g. `Left leg broken`; or for a blast breaking several limbs at once, one line encoded via `0x80 | mask` such as `Body, left leg, right leg broken`), `Critical`, `Sneak`, or `Critical, Sneak` show in small filled box(es) on their own centered row **under** the bar: dark `STYLE_ON` letters (`SHEET_FLAT`) on `HURT` for broken limb(s) and on `CLAY` for `Critical` / `Sneak` (two boxes side by side with the limb box first when both apply). A new broken limb replaces the old one at once and gets its whole 1.5 s; each stays 1.5 s and fades linearly in the last 0.3 s, never through `MENU_NOTES`. Name, bar, and `HP/DT` (`hit_anatomy`) never jump when the box appears or disappears (when `hit_anatomy` is shown, the box row sits below it). Hint 3 yields while a tag box is shown, subtitles (`draw_passing`) clear the tag row, nothing overlaps the crosshair or lower bars, and a tag belongs strictly to `battle.target` and never moves to another name. Tests: `limb_one_replaces_with_full_timer_and_blast_lists_all`, `blast_limbs_fit_in_one_box_under_bar`, `hit_tags_show_boxes_under_bar_named_limb_fade_and_yield`, `enemy_under_cross_bar_priority_throttle_and_lock_switch`.

**24.4** Pad vibration (`runtime/play/shake.*`, `ee/pad.cpp`) pulses lightly on firing, proportionally to health lost on hit, and by nearness on blasts. Default ON, toggleable in Options (saved in `SaveHeader::zero[0]`). Tests: `shake_responds_to_events_and_respects_option`, `shake_option_persists_across_saves`.

**24.5** No motor runs on: at most 0.6 s without a new event, and silenced on any open page, in pause, when disconnected, and before every `load`. Tests: `shake_stops_after_timeout_pages_and_load`, `no_motor_runs_on` (while aimed shots leave the world is slow, the motors are not), `playcheck::main` (`load_shake_max` enforced on all 30 lists).

**24.6** Hold-L1 target lock (`runtime/play/lock.*`, `proofs/tla/LockOn.tla`) locks onto a living, reachable, visible enemy inside 20 deg of the cross using `aiming_gather`/`aiming_look_at` (soft turn <= 4 rad/s, 1 ray / 0.25 s while held, right stick Y shifts belly to head, right stick X flick >= 0.7 / < 0.3 switches while locked or during 2 s `WORLD` drop grace). Reloading keeps the lock; VATS (`L2`), pages, invalid weapon, option off, player death, and loads drop `HARD` (fresh L1 press required); `L2` while locked passes `prefer` to `open()`. Option `Aim: lock / free` defaults ON (`SaveHeader::zero[4]`); list digests run with `free` (`24.8`). Tests: `lock_law_fuzz_and_mutants`, `lock_hands_target_to_vats_and_requires_new_press`, `lock_option_persists_across_saves`, `lock_hud_draws_brackets_and_yields_to_cross`, `proofs/tla/run.py --only L`.

**24.7** The five levels of difficulty, usual one in the middle: what the player deals counts 2, 1.5, 1, 0.75, 0.5 times and what they bear 0.5, 0.75, 1, 1.5, 2 times (`level_deals`, `level_bears`; NVForever's rows, and a guess there), once for each harm: a shot, a blow, a blast, their own blast, a fall, and what a limb takes of them. What others do to each other, and how they fall, is as at every level; so is experience. Chosen in the options at any time; the next harm knows it, `GetGameDifficulty` answers it, death does not change it, and a save brings its own (`SaveHeader::zero[5]`; without one, the usual). No model: it is one number that nothing else changes. Tests: `each_harm_is_multiplied_once`, `a_fall_is_borne_by_the_level`, `the_level_is_chosen_in_the_options_and_kept`, `death_does_not_change_the_level`, `GetGameDifficulty` in storycheck's `functions`. Broken on purpose in twelve ways (twice or not at all to a hit or a blast, the two rows exchanged, others touched, a fall left out, not told to the story, not saved, an old save at another level, round at the end, scripts told the usual): each is noticed. How the fights go at each: `playcheck levels <files> tools/raid.errands`, and with `town`: from level to level neither deaths nor rounds become fewer, and the hardest can still be won.

**24.8** At the usual level every list keeps its digest, picture by picture: the 30 lists were run with the program from before 24.7 and with this one, and are the same.

**24.9** Control hints (`runtime/play/hints.*`) are a table of 6 rows, the last two for calm play (down on the d-pad: wait, after standing still without walking or looking about for 20 s on end outside a fight, once after each start or loading; sleep, after a second in bed, up to three times; never again once pressed), with one clock per row (no TLA+ model, verified by randomized table tests). Hint 1 (`R1`), Hint 2 (`L1` lock, learned after 0.5 s twice), Hint 3 (`R stick` flick, drawn below the `24.2` bar while locked), and Hint 4 (`L2` VATS via `aiming_could`, gated on Hint 2 when lock is enabled/present on the disc or Hint 1 when lock is absent) are all wired. Beside the health bar when hurt, what up takes (24.17) has a key cap reading `Up` (not the menus' double-arrow `BUTTON_UP`). Rules: clears on action or after 6 s; at most 3 shows per fight with 20 s gap (1 per start/load for wait); learned hints stay silent except once at fight start after 20 min unused; never shown over story notes, spoken lines, open pages, VATS, `CROSS` prompt, `24.2` target bar (except Hint 3 below it), or `Reload`; dedicated HUD line (not `MENU_NOTES`); `"Hints"` option default ON (`SaveHeader::zero[2]`), learned bits in `zero[3]`; outside `play_digest`. Tests: `fight_hints_table_randomized_rules`, `fight_hint_draw_weapon_shows_after_2s_and_learns`, `hints_option_and_learned_persist_across_saves`, `fight_hint_renders_at_label_and_yields_to_bar_cross_reload_notes`, `the_key_to_wait_is_told`, `health_cure_key_says_up_without_overlap_at_both_sizes`.

**24.10** While the player crouches (`g.me.low`) and `Options::hints` (`SaveHeader::zero[2]`, 0 extra bytes in `SaveHeader`) is ON, `Hud::sneak` projects NVForever's four detection states (`detection.rs:595-641`, `hud.md §9`) from existing `minds` state with zero extra rays and no change to `play_digest` or `Hud::known` (`11.16`): `4` (`Danger`, warning colour) when a living, visible, non-asleep, non-ghost actor (`HEALTH > 0`) fights the player (`mind->enemy == player` and not `Foe::SEARCHES`; `w.waits` only when `f.sees` or `doing ∈ {SHOOTS, STRIKES, THROWS}`); else `3` (`Caution`, warning colour) when a non-`MATE`, non-`HELD` such actor searches for the player (`mind->enemy == player && f.doing == Foe::SEARCHES`, or `!mind->enemy && f.wary > 0 && f.wary_me`); else `2` (`Detected`, HUD main colour) when a non-`MATE`, non-`HELD` such actor has `mind->knows == story::KNOWS`; else `1` (`Hidden`, muted colour). Non-hostile actors are not ray-cast today (`0` extra rays), so `Detected` only reflects hostile actors who see the player without fighting them. Words are plain short words of our own (`Hidden`, `Detected`, `Caution`, `Danger`; `STORY.DAT` lacks the original defaults). Hidden while standing, when `Hints` is OFF, when `hud.away` or `m.quiet`, and on `Page::TALK`, `Page::AIM`, and all menu pages. Stateless per-step projection (`f.wary_me` sits in existing 2-byte padding after `Foe::weapon`; `sizeof(Foe) == 320` locked by `static_assert`, `+0 B` in `Foe`, `+4 B` in `Hud`), so no TLA+ model is needed. Tests: `hidden_states_follow_nvforever_priority_and_exclusions`, `hidden_sign_updates_from_minds_and_options`, `sneak_sign_renders_four_states_and_yields_to_hints_pages_away_quiet`.

**24.11** When `00104EAE` or `0015EC5B` is completed without failing, nobody fights the player, nobody has talked, no page/bag is open, and no item has been taken for 20 s, one plain page of our own (`Page::ENDING`) opens with no names, sides, or story text. The quest check refreshes every 8th step and on load/arrive/revert. It opens once per game and that bit is saved (`SaveHeader::zero[1]`); the world remains open after closing it. Tests: `ending_page_opens_once_after_20s_calm_and_persists`, `making::a_hurried_press_does_nothing_to_the_page_that_comes`.

### What the d-pad brings (`24.16`–`24.20`)
`runtime/play/quick.*`, `proofs/tla/Quick.tla`; the model came first. Five places for weapons and one thing on up; they lie in the menus beside the options, 14 bytes, and in the head of a save where zeros were (`format/save.md`).

**24.16** From a weapon with a place a press goes to the next one that can be used that way, round; from any other weapon, or bare hands, back to the place used last, and if that cannot be used to the next. R2 in the bag gives the first empty place or takes one away. A place whose weapon was sold, put down or thrown waits for it, until all five are taken and another weapon needs one: the bag shows only what is there, so nobody could free it by hand. A sixth beside five that are there is refused in words, so nothing is lost by a press.

**24.17** The sign beside the health is what up takes and how many there are, dark when a press would be refused: of what heals when a quarter of the health is missing, of what only mends limbs when one is below 75, of all else in a fight while it does not work yet. Key and sign ask one function (`menus_up`). A press that does nothing says why, except to who is well. The player of code chooses what `menus_cure` finds best before it presses.

**24.20** The first time that the bag is open on a weapon or a thing to take, a line under it says what R2 is for (`R2: left and right bring this weapon` or `R2: up on the d-pad takes this`), where the weight stands otherwise. Weapon and aid are tracked separately (`QUICK_TOLD_WEAPON`, `QUICK_TOLD_AID`, marked seen while open and committed on `book_begin`), so opening the bag with only one kind does not silence the other when it appears later. R2 works only on the bag tab.

### Opening film (`24.12`–`24.15`)
`format/film.md`, `proofs/tla/Film.tla`, `runtime/core/film.{h,cpp}`, `converter/crates/film/`. Tests: `corecheck/tests/film.rs` and `converter/crates/film` unit tests. The film lies behind `LOADS.DAT` at offsets `56..72` of its 80-byte head (`film_sector`, `film_bytes`, `film_kind`, `film_reserved`); `film_sector == 0` when absent or when `ERRANDS.DAT` is on the disc.

**24.12** `valid_header_and_chunks_pass_and_corruption_is_refused`, `fifo_playback_read_error_and_corrupt_chunks_drain_cleanly`, `audio_lead_clock_drops_frames_more_than_50ms_late`, `timing_waits_ahead_and_caps_at_100ms`, `audio_channels_start_together_and_end_without_restart`, `audio_uploads_stay_within_ring_and_hit_wrap_exact`, `idec_skip_bits_matches_mpeg2_slice_reader`, `broken_films_are_refused_and_drain_cleanly`, `word_sum_matches_and_es_buf_compacts_only_when_needed`. Header uses IEEE CRC-32; `FILM` v3 chunk bodies use 32-bit word add + rotate-left 1 (`film_word_rot_sum()`). Magics, version (`3`), kind (`1`), dimensions, audio rate/channels, alignment, bounds (including `max_chunk_bytes <= 768 KiB` and remaining bytes inside `total_bytes`), and sums are checked before use; words and their checks are laws 40.1–40.5 below. `FilmEsBuf` keeps a read cursor and compacts via `memmove` only when a new piece needs room. Direct PS2 IPU `IDEC` skips `FILM_IDEC_SKIP_BITS = 5 + 1 + 1` (`7`) bits before MB 0's `macroblock_type` and `film_slice_qsc()` refuses `(slice[4] & 0x06) != 0x02` or `qsc == 0`. Audio leads the clock: `film_timing()` drops frames `> 50 ms` late (`FILM_LATE_SECONDS = 0.05f`, `dropped_frames`), waits when `> 50 ms` ahead (capped at `100 ms` after the last shown frame while still pumping pad, disc, and audio), and shows otherwise. `film_audio_plan()` keeps uploads 64-byte aligned and inside `STREAM_RING` (allowing 16-byte tail only at `eof`), starts both stereo channels in one order once both have data, emits zero `stop` orders on natural end, and stops started channels once on abort.

*Buffer drain (`proofs/tla/Film.tla`):* `reads_drain_waits_for_in_flight_piece_before_freeing_memory`, `film_leave_drains_from_any_playing_state`. Checked by TLC 1.8.0 via `proofs/tla/run.py --only FM-` (`FM-1` 654 states, `FM-2` 2,052 states; 7/7 intentional mutants caught, including `FM-3` `leaves without draining` via `LeaveEarly`). On EOF, skip, early caller exit (`film_leave()`), or read/CRC failure, the player enters `FILM_DRAINING`, drops queued reads and full slots, waits until any in-flight `READ_FILE` piece completes (`reads_drop` returning `false`), and only then marks `film_memory_free` true so region memory can return.

**24.13** `two_press_skip_follows_law_24_13`. Every "New game" plays the opening film when `ERRANDS.DAT` is absent and a valid film is present, including a second "New game" after returning to the title or loading a save. Any button shows the skip hint for `3.0 s` without ending the film; while the hint is visible, `CROSS` or `START` ends playback immediately and drains queued reads.

**24.14** `encodes_deterministic_intra_stream_with_sequence_headers`, `dct_table_literals_match_cosine_basis`, `downscales_2x_and_general_planes_deterministically`, `lp_taps_sum_is_unit_gain`, `streaming_matches_single_shot_and_keeps_snr`. `kind = 1` (pure-Rust intra-only MPEG-2 MP@ML 4:2:0 `640x336` at `~8 Mbit/s` target + `24 kHz` stereo SPU2 ADPCM, using exact IEEE-754 bit literals for `DCT_COS`) is deterministic and converts the full `289.733 s` (`8,692` frames) source in `48.09 s` (`255,584,256 B`, `max_chunk 624,640 B`), with zero `ffmpeg -v error -xerror` errors across all `8,692` frames. Full-film PSNR (`8,692` frames): `avg` min `35.67 dB`, median `44.96 dB`, mean (finite) `44.39 dB`, `364` lossless (`inf`), `0` frames (`0.00%`) under `33 dB`; `y` min `34.20 dB`, median `43.47 dB`, mean (finite) `42.96 dB`; frames `870..1200` `avg` min `35.67 dB`, median `36.95 dB`, mean `37.67 dB`. The `kind = 2` still-cut fallback was removed after moving pictures passed PCSX2.

**24.15** After the opening film ends (naturally, by two-press skip, or on error), `region` has the exact same size in bytes as before it started, repeated ten times in a row in PCSX2 (`runtime/ee/game.cpp` calls `region_release()`, runs `film_play()` which stops IPU/DMAC via `ipu_stop_all()`, calls `film_leave()`, drains any in-flight `READ_FILE` piece, stops stereo audio, and frees every buffer, then calls `region_start()`). Verified across 10 consecutive plays in PCSX2 (`diag60.iso`, `mem_before == mem_after == 0x43b800`): play 0 (`TITLE`) `27,361,280 B`, play 1 `27,377,664 B` (`+16,384 B`, one `region.cpp` `STEP` after newlib `dlmalloc` coalesces/extends `sbrk` following `3.38 MiB` alloc/free), plays `2..10` all `27,377,664 B` (`delta = 0 B` every time).

*Broken on purpose* (11 breaks on `runtime/core/film.{h,cpp}`, all caught by `corecheck --test film`): freeing a slot while `reads_drop` returns `false`; skipping on the first press; ignoring chunk payload checksum; never dropping late frames; omitting the chunk-vs-`total_bytes` EOF bound check; `FILM_IDEC_SKIP_BITS` `7 -> 6`; removing `FILM_MAX_CHUNK_BYTES`; omitting `enter_draining` in `film_leave()`; omitting the `100 ms` wait cap in `film_timing()`; omitting the `STREAM_RING` room clamp / 64-byte alignment in `film_audio_plan()`; allowing single-channel audio start in `film_audio_plan()`.

*PCSX2 verification (`film2`, `FILM` v2, PCSX2 v2.8.2):* full `8,692`-frame `FNVIntro.bik` played in `290.67 s` (`0.997x`, **`8,688` shown, `4` dropped / `0.046%`**, down from `301`; predicted `<= 12`), `aud = 289,754 ms`, `max_sk = 98 ms` (`<= 100 ms`; `0..90 s`: `max_sk = 49 ms, over_50ms = 0, dropped = 0`; `120..289 s`: `4,226` frames in `50..98 ms` from `30.00` vs `29.97 Hz` drift), `compacts = 471`, peak new-piece frame `sum = 6.91 ms, copy = 18.82 ms, dec = 3.11 ms, show = 3.34 ms`, `s0=1/0, s1=1/0` (`0 ms` L/R start skew on `diag60`), smooth stereo fade to `-100 dB` (`peak 0`) in last 2 s, two-press skip verified (`s0=1/1, s1=1/1`), all 4 broken films (`bad_trunc`, `bad_crc`, `bad_early_b7`, `bad_oversize`) landed cleanly in the first room, and `10x` consecutive plays held exact `27,377,664 B` (`delta = 0` on plays `2..10`). `converter/crates/film/src/bik.rs` pre-validates Bink headers/frame tables/audio packet lengths and wraps `infinitier_bik_decoder` in `catch_unwind` (`corrupt_bik_inputs_return_err_without_panicking`).

### Words of the opening (`40.1`–`40.5`)
`converter/crates/film/src/words.rs`, `converter/crates/film/src/container.rs`, `converter/crates/gamedata/src/story/mod.rs`, `converter/crates/fnvps2/src/opening.rs`, `runtime/core/film.{h,cpp}`, `runtime/ee/intro.cpp`.

**40.1** `words_found_by_likeness_are_ordered_and_sure`, `noise_and_tones_as_voices_under_louder_music_are_found`, `missing_or_silent_voices_leave_no_words`, `two_alike_voices_are_refused_as_unsure`, `a_voice_out_of_order_is_refused`, `a_film_of_290_seconds_is_found_under_budget`. `words::locate()` resamples film and voices with a windowed sinc and our own radix-2 FFT, keeps 300–3400 Hz, and computes normalised cross-correlation for every place by FFT convolution (film spectrum reused; two voices share a complex forward and inverse transform). A place counts only with likeness ≥ `0.6` and at least twice the next best place more than `0.5 s` away. Every voice must be found once, in order and without overlap; otherwise `Failure` gives one note and the film is written with no words. Time and memory were measured on a 290 s made-up film at 24 kHz with 16 voices: about 6–8 s and 145 MB peak including the synthetic input (the algorithm's own arrays stay under 120 MB), below the 20 s / 200 MB limit.

**40.2** `narration_reports_missing_topic_lines_responses_text_and_voice`, `narration_needs_exactly_one_voice_file`, `narration_letters_match_talks_and_refuse_empty_or_long_lines`, `attach_opening_film_skips_for_errands_or_missing_file`. `Tales::narration("VIntroNarration")` reads the topic through `GameData` as talks do (`lines_tried`, `shown_text`), takes each line's recording from the voice bank (`one voice file each`), and returns a note on a missing topic/line/text/voice or more than one voice. `opening.rs` encodes text with `story::letter` (Windows-1252, unsupported characters become `?`, as talks store text), decodes OGG/WAV voice files through `speech::record::sound`, extracts the film's stereo ADPCM sound with `words::film_audio`, and on any failure prints one `Note: the opening film will have no words: ...` and leaves FILM v3 without `FWRD` sectors.

**40.3** `film_v3_writes_words_behind_head_with_checksum`, `words_limits_are_refused_before_a_container_is_made`, `valid_header_and_chunks_pass_and_corruption_is_refused`. `format/film.md` v3 has `words_sector=1`, `words_bytes` (sector multiple), `word_count` (0–64) and `words_crc32` in the header; `header_crc32` is CRC-32 of the 2,048-byte header sector with offset 56 zeroed. The `FWRD` v1 block is 32 bytes plus 264-byte entries (`u32 from_ms`, `u32 to_ms`, 256-byte NUL-ended Windows-1252 text, at most 255 letters), CRC-32 over the entry bytes. Chunks start after the words sectors. Both writers refuse out-of-order, overlapping, past-the-end or invalid-text tables before changing the container. The runtime header check accepts version 3 only; older v2 is refused.

**40.4** `film_words_are_checked_timed_and_broken_at_spaces`, `film_words_header_and_table_checksums_and_lengths_must_agree`, `fuzz/words.cpp`. `film_check_words()` checks magic, version, count/used bytes, reserved fields, CRC-32, `from < to <= duration_ms`, ascending non-overlapping times, non-empty NUL-ended text within 256 bytes and zero after its end. `film_set_words()` rejects a bad table into null, so `film_words_now()` answers nothing while the film plays normally. `film_words_now()` uses `audio_seconds` (the sound leads), finds the active line, splits it at spaces into parts of at most two lines of `FILM_WORD_WIDTH = 560` dots by `text_break`, and gives parts time in proportion to their letters. The deterministic mutation test accepts 1,316 damaged-but-valid tables and asks each at eight times; `fuzz/words.cpp` does the same under ASan/UBSan.

**40.5** `subtitles_start_on_and_can_be_turned_off`. `menus_start()` sets `Options::subtitles = true` (the playcheck test holds the default and toggling); `game.cpp` passes `game.menus.options.subtitles` to `film_play`. `intro.cpp` reads the `FWRD` sectors into a temporary buffer, calls `film_set_words`, and `build_overlay` draws the active part's lines with `text_write` in the black band below the picture (`picture_bottom = 380`; picture `44..379`, band `380..425`), measuring the real letter boxes from the font so they stay inside the band and above the television cut at `TV_BOTTOM = 425`, never on the picture; the skip hint stands at `HINT_Y = 16` in the band above. `OVL_SCRATCH_WORDS = 4096` (16 KiB) holds hint plus two subtitle lines (at most ~3,500 words). `intro.cpp` is console-only and is not compiled by the PC test toolchain.

*Broken on purpose* (ten breaks, all found): next-best likeness rule, out-of-order refusal, words-sector offset in film audio, acceptance of `FILM` v2 headers, overlapping word times, nonzero bytes after a word's ending zero, splitting a sentence into parts, sharing a sentence's time by letters, subtitle clock following the picture instead of the sound, and subtitles starting off.

## 25. Loading page
Format: `format/loads.md`; reader: `converter/crates/gamedata/src/story/loads.rs` (excluded from the land cache key); writer and validator: `converter/crates/roomtool/src/loads.rs`.

- **25.1** The page changes nothing: all 30 lists give the same digests as before, and saved games stay readable.
- **25.2** Order: page ready, reading, page finished, textures of the new place, first picture. No texture is written while a picture that uses its memory is under way (test with a record of the calls on the PC).
- **25.3** Every block that a head names lies within the file, on a sector's edge; a bad file gives today's way (kept and fuzzed like the other formats).
- **25.4** A tip fits in its band with our font at 640 wide, for all records that are on the disc; one that does not fit is left out and counted.
- **25.5** Each place on the disc has at least one page; the same one never comes twice in a row.

**No TLA+ model**, and why: one thread, one fixed order, nothing survives a save. The one danger is 25.2, and a test that records the calls shows it.

## 26. Things wear out
`runtime/story/wear.cpp` (what is left, who has it), `play/fight.cpp` (what a worn weapon does), `format/story.md`. After NVForever's `condition.rs` and the numbers of the game's own data; the player's things only: whoever else fights has a
new weapon and new clothes, as before.

**26.1** `so_many_shots_are_in_a_gun`, `bare_hands_never_break`, `a_blow_wears_only_when_it_lands` (`playcheck/tests/worn.rs`), `a_hit_wears_what_it_hits` (`storycheck/tests/wear.rs`), and `ten_thousand_things_wear_as_nvforevers` for the sums. **26.2** the last of these for armour,
`ten_thousand_hits_and_shots_are_as_nvforevers` for weapons, and `a_worn_weapon_does_less` in the running game. **26.3** `what_is_broken_leaves_the_hand_until_it_is_mended`, `so_many_shots_are_in_a_gun`; in the bag `a_worn_weapon_is_mended_in_the_bag`.
**26.4** `the_used_one_leaves_last_and_stays_as_it_is`: things given, sold, laid into chests, worn and mended by chance. What a task needs is not used up for mending: `what_a_task_needs_is_not_used_up_for_mending`. **26.5** `the_nearest_to_new_is_forgotten`. **26.6** `a_gun_breaks_in_aimed_fire`.

**26.7** All 30 lists with a table without rows: the same digests. With the table they are the same, too, for in none of them a thing falls below three quarters: after the whole raid the gun has 90 %. Broken on purpose in 24 ways: no cost for a shot,
for a blow, for a hit, for a blast; a cost for a blow into the air; the hat worn by a hit on the body, all clothes by any hit; rounds that change nothing; a worn weapon and worn clothes as good as new; not a word; what is broken stays in the hand, is found by the cross of
buttons or taken by R1; clothes that fall off; mending that takes nothing or needs nothing; sold or laid into a chest as new, or first; a row of what is gone; the worst forgotten; the better of two counted.
Three were not noticed at first (the cross of buttons, and both of selling) and got their tests: `the_cross_goes_past_what_is_broken`, `a_worn_thing_is_sold_last_and_stays_worn`, and with them `a_worn_thing_goes_into_a_chest_last`.

Ours on purpose:
- Another one of the same kind is always as new: who picks one up from the floor does not know how worn it is in the game's data. So one more mends all of it, whatever the skill; NVForever's formula gives the same for a new one.
- A seller's price does not ask how worn a thing is, and nobody mends for money.
- Clothes at nothing still cover, by 60 %, as in NVForever; only weapons break.

## 27. What is put down
`runtime/story/laid.cpp` (the piles), `play/lying.cpp` (seen and meant), `format/save.md`, model `proofs/tla/Drop.tla` (`docs/proofs.md`). "Near" is the same room, or outdoors two squares of land at most.

**27.1, 27.4** `what_is_taken_up_from_the_ground_is_heard_of` (13.13: its script hears of it at once); `nothing_is_lost_or_doubled` (`storycheck/tests/laid.rs`): 39 games of 400 steps, put down, taken up, gone away, waited, saved and loaded by chance, against a second set of books; more than 100 times each for want of a place, for the time, loaded, and
put on a pile of its own kind. That a pile near by has gone is told: `it_is_said_when_a_pile_near_by_goes`, `too_much_on_the_ground_is_said`. The model asks for the worth of a pile as one number. **27.2** `only_a_long_time_away_takes_it`, and `it_waits_ten_minutes` (`playcheck/tests/laid.rs`) in the running game: nine minutes in the house, twice, and it lies there; eleven, and it is gone.
**27.3, 27.5** `what_may_be_put_down_and_how_it_comes_back`; what the page says `the_bag_says_what_is_put_down`. **27.6** `it_lies_there_until_it_is_taken_up`, through the pages and with a save between; for the bag of the real game `the_bag_can_be_seen` (needs the game).

All 30 lists give the same digests as before: who puts nothing down plays the same game. Broken on purpose in 22 ways, all noticed: what is near waits too; four hours; the oldest here goes though something lies elsewhere, the cheapest by the piece, the newest of the cheap;
what a task needs, and in the air; the used one as new, first, coming back whole, broken and whole again; a pile that stays when taken; never one pile, one pile of two kinds; not seen, seen from other rooms, all of it bags; not under the cross, not at one's feet; a page that
does not ask, puts down one for all, or says nothing in the air.

Ours on purpose:
- In the game what is dropped falls and rolls, and lies for three days or for ever, depending on the room. Here it lies where one stands, sixteen piles, for a while; whoever wants to keep a thing puts it into a chest, and the page says so.
- The rounds in a weapon stay in the bag: here they were never counted apart from the others.
- Nobody else takes it, and nobody minds.

## 28. Sleeping and waiting
`runtime/story/hours.cpp`; the model, written before it, is `proofs/tla/Rest.tla` (`proofs.md`). One function moves the calendar, for a picture and for an hour of rest. A rest is so many single
hours, each whole. The tests are in `storycheck/tests/rest.rs`.

**28.1** `the_calendar_loses_nothing`: from day 0, 5, 127, 250 and 1,000 on, a day and a quarter in pictures and 18 hours at once are two days, to two minutes of the clock. What is too little for a number as a
float is kept beside it (`State::hour_low`, `days_low`), in the save: two numbers of 16 bits that were 0 until then, so saves from before go on, and the law that a loaded game goes on to the last bit
(21.17) holds. Good up to day 2,047. `a_script_may_set_the_clock`: seven numbers that are none, or no hour. Days count what has gone by: a script that sets the hour does not change them, as in the game.
**28.2** `every_midnight_counts_however_long_the_step_is`: 1,246 steps of up to eleven days.
**28.3** `hours_of_rest_are_hours_of_play`: 60 times by chance the same game rested and played, up to 24 hours. `the_clock_leads_people_elsewhere`: in play only people near the player look at the hour, and nobody waits a night for it;
in a rest everybody does who has a plan with an hour, or who goes home from where the player sleeps would not be back in the morning. **28.4** `what_counts_play_stands_still`: after 24 hours of sleep and with the clock put back, the game is
to the last word the one of somebody who has not slept. As in the original, whose blocks for play run when no menu is open: a script that waits for a day sees it at its next run, once.
Two tasks of the opening set the hour, once each: 00102037 at its beginning (23, while the player is held) and 00104C1C at stage 200, when the player first leaves the doctor's house (8). Who has waited in that house until the evening
steps out into the morning, as in the original; the days that have gone by stay, sellers' chests ask only these, and everybody near looks at their plan again. No script here waits for an hour with a rest of its own. Three ask how many days
have gone by, for the lamps and people of the saloon (0011B039; 00156A94, 14 days; 0017B78B, one day): each compares, so after a rest of many hours the answer is yes once, at its next run. Look again when more tasks are converted.
**28.6** `sleep_heals_and_waiting_does_not`.

The rest of the laws is played, in `playcheck/tests/rest.rs`: `runtime/play/rest.cpp` says when there may be a rest and lets its hours go by, one in half a second; `menu_rest.cpp` is the page.

**28.5** When there is none, why is said, and no time goes: `where_there_is_no_rest` (a script holds the player; in the air; something flies; an enemy is near), `a_body_stays_where_it_fell` (while somebody falls), `nobody_sleeps_in_the_bed_of_others`
(a person's, a faction's; one's own, one's own faction's and nobody's are free). It is asked before every hour: `an_enemy_ends_a_rest`. `the_page_of_the_hours`: from 1 to 24, CIRCLE ends it with the hours that have gone by.
`the_hours_are_not_lost_with_a_life`: when the player has got up, that is a moment to come back to. `the_page_of_sleeping_and_waiting` (`menus`): who sleeps sees nothing but the page.
**28.7** `whole_games_with_rests_come_to_their_end`: the story of Kilnlight 16 times with 22 to 48 rests by chance, 7 to 22 days in all: none is stuck, and the player has the same things in the end as without. On the land, on request: `playcheck whole <folder> tools/raid.errands rests=60 mild`, and
`town.errands`, 60 games with up to 89 rests each, 267 hours in the middle one, and the same 60 without: 57 and 58 come to their end. In the three that do not, animals kill the teacher before the lessons are over, which two of them have without rests, too. What the watcher finds
is as rare with them as without: a goal undone again 10 times and 8, one line too long in each, and one jump: somebody goes on while the player waits an hour and looks on. `people_are_where_their_hour_leads`,
`the_hour_leads_through_a_door`, `a_script_may_lay_the_player_down`, `a_way_half_gone_is_not_begun_anew` (from 12 places on it, it ends once), `a_round_goes_on_where_it_was`, `who_searches_gives_up`, `action_points_come_back`, `nobody_sits_down_on_the_player`.
**28.8** `a_rest_is_saved_whole`; what is new in the save was 0 before, and its version stays.

Broken on purpose in 13 ways in the story and 31 in play, all noticed; two of the first 24 in play only after a test was added for them.
## 30. World map
Format: `format/loads.md` (`LOADS.DAT` v2, `WMAP` v1 tail); core: `runtime/core/wmap.{h,cpp}`; UI: `runtime/play/menu_map.cpp`; console glue: `runtime/ee/map.{h,cpp}`; model: `proofs/tla/MapLoad.tla` (`MP-1` to `MP-6`).

- **30.1** `LOADS.DAT` accepts v1 (`map_sector == 0`, `map_bytes == 0`) and v2 (sector-aligned `WMAP` v1 span after all `LPAG`, `LEMB`, and `film` blocks, non-overlapping, `<= file_sectors`, `<= 24,576` B). `wmap_check()` verifies magic, version, CRC-32, finite bounds (`min < max`), power-of-two dimensions (`0x0` or `<= 256x128`), aligned non-overlapping sections, `marker_count <= 186`, `names_bytes <= 2,048`, and NUL-terminated marker names. Bad or missing `WMAP` falls back to vector-only mode without stopping. Tests: `corecheck/tests/wmap.rs`, `roomtool::wmap::tests`.
- **30.2** Zero permanent RAM outdoors while closed (`CLOSED => map_ram == 0`). Opening uses at most `24,576` B transiently via `region_top_take()` (releasing raw texels after band-by-band VRAM upload by bouncing compacted metadata through a temporary `region_take()` slice so only `<= 5,120` B metadata stays in `region_top` while open, or `0` B if fallback); VRAM is allocated only past `room_address` when it fits without evicting room textures. Closing (tab change, Book close, `load()`, film) waits via `renderer_wait()` before releasing VRAM and `region_top_free()`. Checked by TLC (`MP-1` to `MP-6`) and `map_lifecycle_respects_dma_and_zero_ram_when_closed`.
- **30.3** `wmap_project()` maps world `(x, y)` monotonically to screen pixels in both cropped `area` and `full` zoom modes and clamps outside bounds. Indoors, or when an active quest target lies in another room, the outdoor door link position is shown. Markers start discovered when `flags & 2` or within `4,096` units of the player. Tests: `map_projection_zoom_doors_and_discovery`, `map_exterior_link_and_discovery_threshold`.
- **30.4** Opening, zooming, or closing the Map tab adds zero bytes to saves and leaves story state, RNG, and `play_digest` unchanged; Kilnlight / stories without an exterior world keep the existing tab count unchanged. Tests: `map_tab_preserves_digest_and_kilnlight_tabs`.

## 31. Soft ground shadows
Core: `runtime/core/chain.cpp`, `runtime/core/chain.h`, `runtime/core/style.h`; play: `runtime/play/people.{h,cpp}`, `runtime/play/play.cpp`; console glue: `runtime/ee/renderer.cpp`, `runtime/ee/show.cpp`. Procedural `32x32` `GS_PSM_8` radial alpha texture (`SHEET_SHADOW`, 4 pixel blocks + 4 CLUT blocks = `2.0 KiB` fixed VRAM after `SHEET` in `lay_out()`, leaving `~7.0 KiB` on the tightest land square and `~63 KiB` typical; `0` converter edits, `+2,560 B` `.bss` on EE [`game +432 B`, `scene +392 B`, `Drawing::shadows::pending +1,728 B`, `sheet_tex0 +8 B`], `0 B` in saves).

- **31.1** Each drawn visible person or animal (`!(a.gone_mask & 1u)`, not waiting, not lying in bed `sits == 2`, not bare mirror) casts at most one soft round shadow of two triangles drawn from `SHEET_SHADOW` before sprites.
- **31.2** Every shadow lies flat on the ground surface found by a downward ray cast (`SHADOW_REACH = 200 u`, `hit.normal[2] >= 0.35`, tilted to its normal, lifted `0.5 u`, no depth write, border texels zeroed). When land is unloaded or no ground lies within `200 u`, no shadow is emitted.
- **31.3** Shadows are purely visual (`people_shadows(g, false)` / `shadows_off`, `0 B` in save, exact `play_digest` unchanged) and fit strictly inside `chain_words` (`registers_words(1) + batch_words(MAX_ACTORS * 6)`, at most one batch of `72` vertices plus one texture switch, clipped triangles through `CUT_BATCHES`).
- **31.4** All shadows together cost at most `0.1 ms` per picture on PCSX2 (`draw_us` delta against an earlier commit); if higher, default `shadows_off = true` or omit from release. Measured in PCSX2 (2026-12-28: `480s` turbo `town`, `28,566` frames, `65/100`, `digest 1188037146`): `draw_ms p50=0.24 / p99=0.51 / max=0.58` (`0.00 ms` p99 delta against the earlier commit's `0.51 ms`), `ROOM11 free_kib_min=2,609 KiB`, `late=0`, `lost=0`, `faults=0`, `clip_lost=0`, `ee_ms p99=11.43 / max=17.24`. Visual PNGs checked under `next/build/films/2026-12-28_0212_62e4e918_bong-mem/`.

## 34. Day and night (way 1)
`runtime/core/daylight.{h,cpp}`, `runtime/core/chain.cpp`, `runtime/play/play.cpp`, `runtime/play/save.cpp`, model `proofs/tla/DayFade.tla`. Optional switch in `Options::day_night` (`SaveHeader::zero[6]`, `0`/`1` = on, `2` = off).

- **34.1** At `HOUR == 15.5` (within `1e-4`), with `day_night` off, or in any interior room (`g.land == nullptr`), `day_eval` returns `active = false`, `chain_build` takes the untouched `packed` path with `g.room->background` and no horizon band, and `g.glow.even` is untouched.
- **34.2** `day_eval` interpolates 9 cyclic keyframes derived from `Places::day("WastelandNV", [-71190, 2163], h)` normalized to `15.5` with a playable night floor, clamps `land <= 1.0` (`LAND00.DAT` max vertex RGB is `[255, 247, 182]`), `sky <= 1.99` (sky vertices are `128`), and `actor <= MOST_TINT`. Sky dome textures are detected once per piece by `w == 256 && h == 128 && kind == OPAQUE && span >= 22500` (`sky::FAR / 4`).
- **34.3** `day_fade_step` triggers one `0.45 s` dark fade when circular `|ΔHOUR| > 0.25`, swaps `shown_hour` to `target_hour` at the dark peak, and resets immediately to `IDLE` whenever disabled, indoors, or arriving in a room. Checked by `DayFade.tla` (`DF-1`..`DF-4`). While the hours of a rest go by the light waits: one dark moment at its end, not one for each hour.
- **34.4** *(Commit 2)* Optional `LAMP` tail behind `STORY.DAT` (`aim_behind()` pattern; `0` new disc files; legacy `$F` / `files_full` without tail run with `0` halos). Night-inverted `LIGH`/`XEMI` (`000B362F`/`00171CDF`, day RGB `< 0.02`) emit additive `TEXTURE_GLOW` halos with warm night RGB `(255, 207, 117)` ramped smoothly across `18:00..20:00` and `05:00..07:00`, off at `15:30` and daytime.
- **34.5** `g.glow.even` is restored at the end of `play_show` so `minds.cpp` detection never changes; 32/32 errands keep identical digests. Measured in PCSX2 (2026-12-27: `HOUR=0.0` & `TIME_SCALE=0.0` pinned from errand 87): `town` `100/100` (`42,351` frames, `ROOM11 free_kib_min=2,645 KiB`, `late_max=0`, `fight_00 late_delta=0`, `ee p99=15.80 ms max=21.47 ms`, `lost=0`, `faults=0`); `raid` `95/95` (`44,496` frames, `ROOM11 free_kib_min=2,645 KiB`, `late_max=0`, `fight_00 late_delta=0`, `ee p99=19.66 ms max=27.65 ms`, `lost=0`, `faults=0`). Visual check (`06:00, 12:00, 15:30, 19:00, 00:00`, Options 12 rows, crouch sign at `19:00`) saved under `next/build/films/2026-12-27_2327_e00c8520_ngay-va-dem/`.

Ours on purpose: baked vertex shadows in `LAND00.DAT` remain fixed at `15:30` (noted in `docs/release.md`).

## 36. Movement with a weapon, and in the air
Core: `runtime/core/gait.{h,cpp}`; play: `runtime/play/people.{h,cpp}`, `runtime/play/behind.cpp`, `runtime/play/minds.cpp`, `runtime/play/play.cpp`. One visual switch `GAIT_ON` in `runtime/core/gait.h` (default on; a playcheck test overrides it). Nothing here changes saves, story state, chance, or the digest; laws 36.1-36.6 and 36.7 (`pack_air[48]`, +96 B in `People`) grew `.bss` by 488 B measured (`Walker` 272 B, `People` 10,392 B, `Behind` 312 B; with 45.1 `AimSheet` +16 B, `Game` is 52,168 B, +504 B over 51,664 B, within the 512 B bound); law 36.7 works out the air moment for every body file of the place when it is loaded (and for the player when dressed), remembering files without a moment, so no step after loading searches for an air pose even when somebody appears later. What decides has its own clock (`game_time`, `game_time_before`, `game_mix`, `game_before`) that advances as with the switch off, and `people_seen`, `people_box`, `people_bones` and `people_face` read it and `body.yaw`; the seen movement has `time`, `time_before`, `mix`, `before`, `people_seen_visual`, `people_box_visual`, `people_bones_visual`, `people_hold` and drawing. The lower body takes WALK, RUN or CREEP and the spine, arms, neck and head take AIM, joined with rising shares over the two or three spine bones (base pose copied for the lower bones and target animation for the upper; the hip turns toward the way of the feet by at most 60 degrees over 0.15 s, the trunk back by as much, with 100/80 degree hysteresis beyond which WALK/RUN run backwards). Blows, hits, gestures, missing limbs and falls keep their old paths. In the air the lower body holds the RUN moment with the feet farthest apart (blend 0.1 s in, 0.15 s out after landing); for the armed the trunk and weapon stay at AIM as in law 36.2. `people_box_visual` returns the tight posed box there, and the hand-held weapon and severed parts use the seen bones as before.

## 45. What is told of a throw and of a mine
Core/play: `runtime/play/aiming.cpp` (sheet data), `runtime/play/menu_draw.cpp` (the two lines and note text), `runtime/play/menu.cpp` (mine refusal note), `runtime/play/menu_words.cpp`. The story's `Throw` record is the only source of fuse and reach; reach is shown in metres at 70 units a metre; the warning compares the player's feet with the chosen enemy's feet to that reach (inside includes the edge). Nothing here touches the story, chance, a shot or the digest.

**45.1** `a_burst_says_when_and_how_far_and_who_stands_in_it`, `aimed_sheet_says_fuse_and_reach_and_warns_in_blast` check many throw records, weapons and distances by chance, the edge from both sides (radius - 1 and radius + 1), the words, the warning colour and unchanged digests; `aimed_blast_line_fits_its_page` draws 1,500 sheets with random names, parts, fuses, reaches and warnings and measures every quad (`within`). **45.2** `mine_in_hand_says_why_and_where_an_old_one_lies` checks the refusal line for a mine in hand, then leaves an old mine 2 m ahead and checks the line says where it lies and that the mine stays where it was; `a_launcher_is_aimed_and_a_mine_is_not` remains green. Existing shot and digest laws `who_never_presses_it_plays_the_same_game`, `ten_thousand_aimed_shots_are_as_nvforevers` are unchanged.

## 39. Talks that let people finish, and a button to leave
`runtime/story/talk.cpp` and `story.cpp` (`tick`); `runtime/core/stream.h` (`stream_left`); `runtime/ee/speech.cpp` (`speech_ask`, `speech_left`) and `runtime/ee/game.cpp`;
`runtime/play/play.cpp` (`play_step`), `menu.cpp` (`talk_step`), `menu_draw.cpp`. Model `proofs/tla/Line.tla`. Tests: `converter/crates/storycheck/tests/voice.rs`, the story
with a console made of code; `converter/crates/corecheck/tests/stream.rs`; `converter/crates/playcheck/tests/playing.rs`; `converter/crates/playcheck/tests/menus/talking.rs`.

**Definitions.** A *sentence* is one response of a line. Its *own time* is the seconds of its recording (`response_seconds`), or, without one, as long as its words take to read.
The console has one voice. Before each picture it tells how many seconds of the voice asked for last are still to be heard (`speech_left`); the game keeps that (`Game::voice_left`)
and gives it to the story right before the tick (`Story::voice`). It counts for that tick alone: a tick that is given nothing waits for nothing.

- **39.1 A sentence is over when its recording has been heard, and not before.** When the own time of a sentence is over (`talk_goes_on` in a talk, `speech_goes_on` for lines in
  passing), the story looks at what the console said: is something still to come, and is it the voice asked for this sentence? Then it lets it be for this picture. Nothing is told
  meanwhile: not the silence (`HUSH`), not the next response, not what a line does at its end, not the answers. So the mouth, the look at the speaker and all the rest hang on one clock.
  Which sentence the voice was asked for is kept at every `SPEAK` (`asked_voice`): by whom, and whether it was said to the player. The own time of the sentence stands still by
  that: the picture's time is taken from it as ever, and given back (`waits_for_voice`), so that where nothing is waited for nothing has changed, not even what a sentence skipped
  with CROSS leaves to the next one.
- **39.2 What ends a sentence besides.** CROSS (`skip`): at once, whatever is still to come; what follows it in the line is asked for anew and waits for its own recording like any sentence.
  The speaker gone: the talk ends at once, as before. The speaker dead: nobody waits; the own time ends the sentence, and with it the talk. Somebody else asks for the voice: the number is
  no longer this sentence's, and it ends in its next picture. The limit: a sentence is never more than 2 s and a picture over its own time (`VOICE_LATE`), whatever the disc does.
  Without a recording (`NO_CLIP`), or without a console that tells: the number is nothing, and all is as before, to the picture.
- **39.3 What the console tells.** `stream_left`: nothing while no voice runs or none was asked for (`speech_ask`; `speech_play` asks for nothing: a test of the flow may still use it); a
  thousand million (`STREAM_WHOLE`) while the length is not known yet or the sound goes round; else the seconds of the recording less the seconds heard, and never less than nothing.
  `game.cpp` reads it once a picture, before `play_step`, and puts it in `Game::voice_left`. These lines of the console cannot be compiled here: this place has no compiler for it.
  They were read line by line, and the story and the stream were tested on either side of them.
- **39.4 CIRCLE leaves a talk.** `Story::way_out`: the first answer shown that ends the talk and does nothing else (`ends`, and not `LINE_ACTS`); else none. `talk_step`: while somebody
  speaks, CIRCLE is CROSS (a page further, and at the last page the line is skipped); while the answers are shown, CIRCLE chooses that answer exactly as CROSS would (`choose`), so
  its words are said and the talk ends as after any farewell, 9.32 included. Where there is none, nothing is chosen and it is said: `TOLD_NO_WAY_OUT` stands in place of the speaker's
  name while the refusal lasts (3 s), unless another sentence begins or other answers come sooner. CIRCLE is heard as CROSS is: not before the page can hear (`menus_hears`), and not in the
  picture in which the answers come. `draw_talk`: with the answers, the sign of CIRCLE with the word `Leave` at its right, left of CROSS with `Say it`, only where `way_out` is an
  answer; while somebody speaks, the sign of CIRCLE alone beside that of CROSS, only where CIRCLE will be able to leave once the line is over. That is looked for once a line
  begins (`look_ahead`): the answers to come are made for a copy of the talk, as things stand then and for at most `LINES_MOST` lines on (`way_out_ahead`). Nothing is told by
  it, and nothing of it stays: a number drawn for a line of chance among those answers is given back, with the counts of runs and of faults, so the dice stand as if nobody
  had looked and a line by chance comes as it would have without the look. The name keeps clear of the keys.
- **39.5 No missing talk box between sentences, answers, or a page after a line.** `draw_talk` in `runtime/play/menu_draw.cpp` draws what the story holds now, not only what `m.said` already followed: when `k.speaking == 0 && k.answers`, a fresh answer set (`!m.choosing || m.said != answers_id(k)`) draws with index `0` marked (both in `draw_choices` and `"1 of N"`) and a `choice_rows` key that includes `answers_id(k)` so no stale row count is reused; when `k.speaking == 1`, a fresh sentence (`said != m.said`) draws from `part` `0`; when `k.speaking == 2 || k.speaking == 3` (a page follows the line, e.g. trade), the last words stay drawn with their plate without keys. `talk_step` and 39.4 press semantics are unchanged ("a press meant the line before"). Because `talk_camera` reads the plate quad from `out.quads`, keeping the plate drawn on every picture prevents the 1-frame camera jump.

Checked by `Line.tla`: L-1 `NotCut` (39.1), L-2 `NotLong` (39.2, the limit), L-3 `WaitsOnlyForTheVoice`, L-4 `EverySentenceEnds` (`16,514 states, 3,909 distinct states`). Broken once
for each of two rules; what TLC said is in `work/LOG.md`.

*Ours on purpose.* The console has one voice, and a `HUSH` stops it whoever it was for, as before. So the story does not sort `HUSH` by speaker; it only stops waiting for a sentence when
somebody else has asked for the voice. `STREAM_WHOLE` is told for a sound that goes round (music), which nobody waits for: a line does not go round.
*Depends on:* the voice telling its place right, so that a line ends at its last sample (8.1).

## 37. Aiming by hand, and walking
`runtime/core/stick.h`, `runtime/ee/pad.cpp`, `converter/crates/playcheck/tests/stick.rs`. A player with a keyboard behind the emulator said: without the lock every shot misses. One picture of a pressed key turned the view by 4.6 degrees (2.5 with L1 held), and nobody 10 m away is 3 degrees wide.

- **37.1** The look begins slowly. `stick_look` is called by the pad alone: the errands write where they look themselves, and keep their digests. Each picture, one axis of the right stick gives a share of the speed of turning:
  - Up to 0.25 of a push nothing, as ever. Just behind it the turn begins at nothing: byte 160 (0.255) gave a quarter of the speed, 35 degrees a second; it gives 0.006.
  - Up to 0.9: the square of the push's share of the way from 0.25 to 1, at once, the same in the first picture and in the hundredth. At the usual speed of turning (137.5 degrees a second): 0.3 gives 0.6 degrees a second (41 before), 0.5 a ninth, 15 (69), 0.7 gives 0.36 of the speed, 50 (96), 0.9 gives three quarters, 103 (123).
  - Over 0.9: that times a rise from a twelfth of the speed to the whole in 0.4 s, taken as the mean over each picture. From rest 0.1 s of a whole push turns 1.50 degrees (13.8 before), 0.2 s turn 6.2 (27.5), 0.4 s turn 29.8 (55.0). Let go (under 0.25), turned back, or back under 0.8: it begins again. Between 0.8 and 0.9 after a whole push it goes on rising where it was, to the square of the push.
  - By the clock, not by pictures: 24, 30, 50, 60, 75 and 120 pictures a second all turn 112.29 degrees in a second from rest, 81.67 % of the 137.5 a key turned before. The option of turning counts as before: 1 turned 27.50 in a second and turns 22.46, 3 turned 82.50 and turns 67.37, 5 turned 137.50 and turns 112.29; with a gun out and L1 held (0.55 of the speed) 75.63 became 61.72. At the console's own rates, 29.97 and 59.94 a second, 112.43. The same time in whole pictures, 1 to 30 of 1/30 s against twice as many of 1/60 s, turns the same within 5 %, and so does a second at 24, 50, 75 and 120: two pictures of 1/30 s and four of 1/60 s both turn 0.843 degrees.
  - One press of 0.07 s turns at most one degree at the usual speed of turning, on both axes and both ways: two pictures of 1/30 s, four of 1/60 s, five of 1/75 s and eight of 1/120 s turn 0.843, three of 1/50 s turn 0.74, one of 1/24 s turns 0.49, and a picture that lasts 0.07 s turns 0.90. Two things are not held and are said here: a press that falls across three pictures at 30 a second, the shortest the game can see there (0.1 s), turns 1.50; and at the quickest turning (10) two pictures turn 1.69.
  - "An eighth" and "at most one degree in 0.07 s" cannot both hold at the usual speed: an eighth is 17.2 degrees a second, 1.20 in 0.07 s before any rise. A twelfth was chosen.
  - Menus and the cross do not change: in a page the right stick turns nothing; the left stick and the buttons are read as before (R3 is a button of the engine, told once); a pad without sticks gives no look; a pad that went and came back begins the rise again.
  - Only the look is slowed. The pad tells the stick as it is pushed apart from the look: `Input::push_x` and `push_y`, what the game read of the stick before (nothing within 0.25, and the byte itself behind it), for all 256 bytes of both axes. `pushed_x` and `pushed_y` give it, and give what a bot writes, which is not slowed. Two things are read at once and are no turn of the view, so they take the push and not the look:
    - The flick of a lock (62.1). During its rise the look of a whole push is at most 0.54 of the speed (the mean of the rise over a picture is at most a half), and the whole of it only from 0.4 s; the line of a flick is 0.7. So with the look a flick on a pad, shorter than 0.4 s, changed no enemy. With the push: a whole push goes to the next enemy on that side in the picture it is pushed; half the stick is no flick, and three quarters is, as before; one push is one enemy.
    - The page of looks (9.33), where the stick turns one's own body and comes near its face. By the slowed look 20 pictures at 30 a second of a whole push turned the body 38 degrees; by the old reading, and now by a pad, 67: picture for picture the same place and the same facing of the body.
  - A pad that was gone begins the rise again, and its time with it. Gone for a second and back with the stick still pushed whole, the first picture gives 0.0835, a twelfth, as the first picture after rest. The time since the reading before ran over the gap once, and the picture was taken for the end of a long one: 0.5417.
  - These three were found after the first writing of this law, by reading again from the pad to the game: the pad had been tried alone, and the lock and the pages with inputs a test writes.
  - `runtime/ee/pad.cpp` cannot be compiled for the console here. In `playcheck` the file itself is compiled against a stub of the library of the pad (`src/padstub`), and `the_pad_reads_the_stick_through_the_look` drives it by a fake of that library.

  What only a person can judge: whether a twelfth is slow enough for a tap and quick enough to be worth pushing; whether 0.4 s is long enough; how the square feels on a real stick. No console has run it.
- **37.2** The cross aims while L1 is held and a gun is out. `Input::from_pad` says that a controller wrote an input: `ee/pad.cpp` sets it, and nothing else does. The errands are played by a bot whose input is not from a pad, so they keep their digests; the bot presses the cross under L1 too (`bot.cpp`: it holds L1 while it attacks, and presses up to heal).
  The four ways of the cross are live in a step when: the input is from a pad, L1 is held, a gun is out and the player may fight, no page is up, the eyes are the player's own, no aimed shots are under way, nobody talks and the player lives.
  - Without a lock the cross moves the crosshair: 6 degrees a second for the first 0.4 s, then 20, whatever the option says of turning (1, 5 and 10 turn the same). One picture of 1/60 s turns 0.1 degree, 0.38 s turn 2.3, from half a second on half a second turns 10, and a second turns 14.4. At 30 pictures a second the same time turns the same. Let go, and it begins again at 6. Up and down follow the option of swapped sticks, as the stick does.
  - With a lock the cross is taken as the stick is. Left and right, once a press: the next enemy on that side, and one enemy however long it is held; with nobody on that side the lock stays. Up and down go along the body: a lock begins at the chest, a fifth of the way up; the belly is 0.14 s down from there and the head 0.53 s up, and the view follows.
  - While the cross is live it changes no weapon, eats nothing and waits for nothing: its press is taken out of that step before any page, weapon or rest sees it. Without L1 all is as before, and with no gun out it is as before under L1 too. L1 let go while the cross is still held: nothing, for a press counts once, until the cross is let go too; L1 held anew with the cross still held, it aims again, from 6.
  - In a page the cross is the page's: with L1 held it turns the pages of the book and aims nowhere.
  - The time a way is held counts only while it aims. Through the book, with L1 and a way held on all the while (30 pictures), the cross aims again from 6: 20 pictures turn 2.0 degrees. The time was begun again only where the cross turned, so it came back at 20 and turned 6.67. The same after a halt of the story, while the eyes are the story's, and after aimed shots (L2). L1 let go in play, the time begins again too.
  - A step of 0.4 s is the edge: the picture in which the fourth tenth ends may turn at either speed.

  What only a person can judge: whether the jump from 6 to 20 degrees a second at 0.4 s feels like a step or like a catch; whether 6 is slow enough to put the crosshair on somebody 10 m away with a key. No console has run it.
- **37.3** Walking. R3, pressed where the press of L3 is heard (no page up, the player alive), changes between running and walking. `Game` keeps it, and it is gone when `play_open` makes a new `Game`: at a load (`save_take` begins one with it) and when a new game begins. Going back after a death keeps the body as it was, crouching and walking. Nothing is written into a save or read from one: `save.cpp` is not changed.
  - Walking cuts what the stick asks to a half, in both ways at once: 115 units a second where the whole stick runs 230; sideways 115; two ways at once no faster. A smaller push stays as it is: a quarter of the way gives 57.5, running or walking. Then all that slows today counts on top: crouched, 131.1 becomes 65.5, the half of the crouch. Who carries too much walks already, at 86.8, and is not slower: R3 cuts nothing for them, standing (86.8) or crouched (49.5), as before R3.
  - The look does not change with it: a second of the right stick turns as before, walking or running. R3 held on changes nothing more: one press, one change. At 30 and at 60 pictures a second the speeds are the same.
  - One short line under the middle of the picture says which, where the sign of sneaking stands, and a line under it when both are there, no letter over another: "Walking" as long as it walks; "Running" for two seconds after R3 turned it back. It hides as the sign hides: with Hints off (R3 works all the same), on a page, away, and quiet. In a page R3 is not heard.
  - Told: `docs/guide.md` (the row of R3; "R3 does nothing" is gone), the hint of L1 in a fight ("hold: lock onto an enemy; the d-pad aims"), and a page of the story that lists the buttons of the game, eight names of controls or more, ends with two lines of ours: "R3: run, or walk. Hold L1 with a gun out: the d-pad aims." A message that names a few buttons in passing is the story's alone. The hints of the beginning of a fight are six, with six bits in a save, and none is about walking: none was added.
  - The errands keep their digests: the bot never presses R3, and the story they play has no page of the buttons that would grow.

  What only a person can judge: whether the line is read in play, and whether two seconds of "Running" are enough; whether half a stick is the right speed for walking; whether R3 can be reached with a keyboard in PCSX2 without letting go of the way (it is a key of its own). No console has run it.
- **37.4** A little help without the lock. `weapon_helped` in `runtime/play/weapon.cpp`, asked by `shoot()` before the spread, for the player's gun; `strike_nearest`, `strike_middle` and `thing_nearer` in `strike.cpp`. `Battle::helped` counts the shots whose middle it moved.
  It comes only with the option of the lock on, for what is shot and not what is thrown, while the lock has nobody, no aimed shot is under way (L2) and no page is up, and only for the input of a pad (`Input::from_pad`). The errands are played by a bot, whose input is not a pad's, and keep their digests.
  - A living enemy who fights the player and can be seen. Of the points of their skin, the one nearest to the line of the shot: within 1.5 degrees of it (the sine of the angle, squared), before what the crosshair's line meets of walls and things, and in reach of the gun. Nobody else and nothing nearer to the line in front of them: not a friend, not who is no enemy yet, not a body, not a thing. Then the middle of the shot goes to that place; where it cannot be seen, to the next place of their skin 6 units from it that can (at most eight are tried). Left or right of them, above them, 10, 20 and 40 m away: the middle goes to the nearest place of the skin, and the line to it meets them first.
  - The crosshair on them already: the middle stays where the player put it (10 m away and 0.3 degrees beside, 5 m away and 0.9, a degree above or below). Beyond 1.5 degrees nothing is done. 20 m away it is given exactly while that nearest place is within 1.5 degrees of the line: with the crosshair 1.75 degrees beside it is 1.49 from the line, and given; from 1.8 (1.54) not. On the other side 1.7 (1.47) is given and 1.8 (1.57) is not.
  - Never through a wall. The crosshair on a wall or on a thing: nothing for who is behind it. Their nearest place hidden behind a beam: the middle goes to a place of their skin that can be seen over the beam, and the line to it meets them. A thing nearer to the line than they are: nothing; farther from the line than they are: it goes to them.
  - Only what is in reach: 40 m away and the gun reaches 30 m, nothing; it reaches 100 m, it goes to them. The option of the lock off: nothing. What is thrown flies the same with the option on and off. While the lock has them: nothing; L1 let go, the crosshair stands where the lock left it, on them. From the first picture of L2 (the world stands still) and in the page of the aiming: nothing; the page gone, it comes again.
  - A shot of many pellets. A pellet of it has no spare by which one that passes within 3 of a point of the skin hits, and the line to a point of the skin only grazes it: the middle goes half of the way from there to the middle of the body, where a pellet is met. Three pellets, 200 shots at 10 m with the crosshair a degree beside: 112 pellets hit before, 273 after.
  - Not for what a bot writes: asked for it, nothing. The same 200 shots at 5 m with the crosshair 2 degrees beside: 135 hit by a pad, 10 by a bot.
  - Measured: hits of 1,000 shots, before and after, by somebody who has just begun (15 of the skill of the gun, strength 5), a rat facing the player, a peg gun that reaches 100 m, the option of the lock on. Before is the same input taken as what a bot writes, which is the shot of the old code to the pellet.

    | Hits of 1,000 | 0 degrees beside | 0.5 | 1 | 2 |
    |---|---|---|---|---|
    | standing, 5 m | 999 to 999 | 948 to 948 | 672 to 672 | 73 to 717 |
    | standing, 10 m | 716 to 716 | 564 to 564 | 276 to 582 | 0 to 0 |
    | standing, 20 m | 284 to 284 | 283 to 278 | 86 to 266 | 0 to 0 |
    | standing, 40 m | 60 to 60 | 80 to 85 | 23 to 85 | 0 to 0 |
    | walking, 5 m | 989 to 989 | 846 to 846 | 627 to 627 | 156 to 643 |
    | walking, 10 m | 579 to 579 | 493 to 493 | 319 to 515 | 0 to 1 |
    | walking, 20 m | 160 to 160 | 153 to 147 | 149 to 174 | 0 to 0 |
    | walking, 40 m | 41 to 41 | 35 to 48 | 33 to 48 | 0 to 0 |

    Of the thousand after, how many were helped: 1,000 in every cell at 20 m and at 40 m with the crosshair 0.5 and 1 degree beside, at 10 m and 1 degree, and at 5 m and 2 degrees; none with the crosshair on them (every cell of 0 degrees; 5 m and 10 m at 0.5 degrees; 5 m at 1 degree), none at 20 m and 40 m with 2 degrees beside; one stray shot at 10 m and 2 degrees, standing and walking.
  - Read from it. Where no shot was helped the thousand are the same to one: nothing else is touched. At 10 m and 2 degrees beside them the nearest place of their body is more than 1.5 degrees from the line: the law gives nothing there. Where all were helped, the crosshair's being 0.5 or 1 degree beside makes no difference that the shot's own noise does not make: at 20 m 278 and 266 standing, 147 and 174 walking; at 40 m 85 and 85, 48 and 48. At 5 and 10 m it gives what a beginner needs: 73 to 717 and 156 to 643 at 5 m, 276 to 582 and 319 to 515 at 10 m. Where the crosshair was near their body already it changes little: 283 to 278, 80 to 85, 153 to 147. All together 9,644 of 32,000 shots hit before and 11,567 after. Walking, it gives less, for the spread is greater walking.
  - The lines cast to find the place are the shot's own, as its pellets are, and are not among the 24 of a step (11.38): a shot is never put off for them. Asked for a pad, they leave `Battle::rays` as it was.
  - Around the middle of the body, measured (600 shots in each place, nothing helped, the crosshair so many degrees from the middle of the rat; to the side, and above or below):

    | Hits of 600 | 0 | 0.25 | 0.5 | 0.75 | 1 | 1.5 |
    |---|---|---|---|---|---|---|
    | 5 m, to the side | 600 | 600 | 568 | 493 | 398 | 205 |
    | 10 m, to the side | 425 | 428 | 327 | 222 | 161 | 15 |
    | 20 m, to the side | 193 | 173 | 177 | 102 | 55 | 0 |
    | 40 m, to the side | 39 | 41 | 41 | 41 | 12 | 0 |
    | 5 m, above | 600 | 600 | 600 | | 600 | |
    | 5 m, below | 600 | 590 | 583 | | 568 | 573 |
    | 10 m, above | 425 | 435 | 426 | | 328 | |
    | 10 m, below | 425 | 416 | 419 | | 323 | 222 |
    | 20 m, above | 193 | 167 | 159 | | 70 | |
    | 20 m, below | 193 | 176 | 121 | | 75 | 23 |
    | 40 m, above | 39 | 46 | 37 | | 15 | |
    | 40 m, below | 39 | 39 | 38 | | 21 | 0 |

    To the other side the same within the noise: 5 m, 0.5 and 1 degree: 566 and 409; 10 m: 347 and 155; 20 m, 1 degree: 49. The body is taller than it is wide beside its middle. At 5 m, to the side: 600 of 600 at the middle and at a quarter of a degree, 568 at half a degree, 493 at three quarters, 398 at a degree and 205 at a degree and a half. Above it: 600 of 600 at half a degree and at a degree. Below it: 583 of 600 at half a degree, 568 at a degree and 573 at a degree and a half. The help takes the middle to the nearest place of the skin, which is the edge of the body as it is seen: from there fewer hit than from the middle of the body (with the middle instead of the nearest place, 999 for 717 of 1,000 at 5 m and 2 degrees beside, 734 for 582 at 10 m and 1 degree), and the order says the nearest place. `hits_fall_as_the_crosshair_leaves_the_middle_of_the_body` holds the table within its margins (1.5 degrees beside: at least 25 on them and at most half of them; left as right; a degree and a half above at 5 m and at 10 m, and below at 5 m; a degree beside: 300 at least at 5 m, 200 at most at 10 m, 75 at most at 20 m), and that in it nothing was helped.

  What only a person can judge: whether 1.5 degrees is the right width (26 cm beside somebody 10 m away, a metre at 40 m) or whether it feels like the gun pulls; whether going to the nearest place of the body, an edge of it, is better than the middle of it; whether it helps enough walking. No console has run it.

## 47. Title pictures and VRAM
- **47.1** GS VRAM totals `4,096 KiB` (`16,384` blocks of `256` bytes). Two `512x448` 16-bit frame buffers and one `512x448` 16-bit depth buffer take `1,344 KiB`; `SHEET` (`512x256` 8-bit + palette) takes `129 KiB`; `SHEET_SHADOW` (`32x32` 8-bit + palette) takes `2 KiB`. That leaves `2,621 KiB` for room textures, models, actors, and title sheets. A full `ROOM00` (`1,983 KiB`) with `models`/`things`/`head`/`bodies` leaves too little room for `SHEET_TITLE` (`129 KiB`) and `SHEET_LOGO` (`17 KiB`, total `146 KiB`). Loading the title room with `title_only = true` omits `models`, `things`, `head`, and `bodies`, leaving `638 KiB` (`492 KiB` spare after both title sheets; `327 KiB` even at the converter's `ROOM_TEXTURES` cap of `2,148 KiB`). A single reusable `512x256` slot (`SHEET_TITLE`) accepts both `512x256` and `256x256` 8-bit uploads in place without leaking VRAM. `Menus::title_logo` draws `SHEET_LOGO` and the subtitle line independently of `Menus::titled` (`SHEET_TITLE`), and optional `title_u`/`title_v`/`title_alpha` control the drawn extent and alpha of `SHEET_TITLE`. On the console `report.title_logo` records whether the name picture is ready, and `tools/smoke.py` checks it on story discs that start on `Page::TITLE`.

- **47.2** `TITLES.DAT` version 2 (`runtime/core/title_pic.h`) holds up to `32` pre-rendered title backgrounds and up to `443` `(place, picture)` entries: sector 0 (`2,048` B, LE, unpacked) has magic `"TITL"`, `u32 version = 2`, `u32 count` (`0..=32`), `u32 title_count`, from byte `16` up to `32` entries of `{ u32 first_sector; u32 crc32; }`, at byte `272` `u16 place_count` + `u16 zero`, and from byte `276` up to `443` entries of `{ u16 place; u8 picture; u8 zero; }`. Each picture spans `65` sectors (`133,120` B): `1,024` B (256 RGBA colours in rooms' palette order, `A = 0x80`) followed by `131,072` B (`512x256` 8-bit indices), with `crc32` covering the `132,096` data bytes. `title_pic_check_header` rejects any truncated sector, wrong magic/version, `count > 32`, `place_count > 443`, non-zero reserved field, overlapping or out-of-range `first_sector`, or tail overflow; `title_pic_check_data` verifies CRC-32 before upload. Any missing file, `count == 0`, bad header, or bad CRC leaves the room fallback (`menus.titled = false`). The console reads the `65` sectors into a temporary buffer, uploads directly into the reusable `SHEET_TITLE` VRAM slot, and frees the buffer immediately (`0` B kept on title or in play). `title_pic_pick(count, clock, last_shown, deterministic)` always returns `0` when `deterministic` is true (bot/tests), and when `count > 1` and `deterministic` is false never returns `last_shown` twice in a row.

## 51. Save-place preview on the title
`runtime/core/title_pic.{h,cpp}` (`title_pic_pick_save_place`, `title_pic_fade_alpha`), `runtime/ee/title_view.cpp`, `runtime/play/menu_card.cpp`; `converter/crates/corecheck/tests/title_pic.rs`, `converter/crates/playcheck/tests/menus/title.rs`. Photographing per-save pictures (`SPIC`) is deferred to `0.2.0` on a separate branch and is not in `0.1.0`.

- **51.1** On Title, highlighting `Continue` previews `waiting_place` when a game is waiting (`has_waiting`), else the newest good save's `place` (`SaveHeader::title.place`) in `TITLES.DAT` v2; `Load` previews the newest good save's `place`; `ASK_LOAD` previews the save under the cursor; returning to `New game`, `Options`, or `Back` restores the same title view. An unmapped place keeps the existing view, and pressing `Load` or `Continue` while background card listing is in flight never drops the press.
- **51.2** Switching to a save's place picture fades in over `1/3 s` (`10` frames at `30 fps`): frame `k` maps monotonically via `title_pic_fade_alpha` to `alpha` in `1..=0x80` (never `0`, which `menu_draw` treats as opaque `0x80`).

## 52. Two-sector root directory, Continue and Title cursor
No TLA+ model is needed here: static two-sector ISO9660 directory parsing is a pure bounded record scan, and the Title cursor/listing/Continue handoff is a small 3-state transition covered exhaustively by PC unit and integration tests.

- **52.1**: `iso::plan_ps2_disc` allows a root directory up to 2 sectors (`4,096` B) only when both `SYSTEM.CNF;1` and `<boot>;1` lie completely in sector 0 (`offset < 2,048`); it refuses if either spills into sector 1 or if the root exceeds 2 sectors (`> 4,096` B). `iso_pvd_root` validates `\x01CD001\x01`, block size `2,048` both-endian, and root LBA/size both-endian with `2,048 <= root_size <= 4,096` and `root_size % 2,048 == 0` (and `0 < root_lba < UINT32_MAX`). `iso_dir_find` scans one sector of at most `2,048` bytes, rejects lying lengths (`len < 34`, `pos + len > sector_bytes`, `33 + name_len > len`), skips directories (`flags & 2`) and multi-extent (`flags & 0x80`), validates LE==BE for LBA and size, and matches `name` ignoring `;1`. On the console, `disc.cpp` keeps `sceCdSearchFile` as the fast path and lazily reads PVD (sector 16) once and root sector 1 (`root_lba + 1`) via `iso_dir_find` in both `disc_find` and `look_for_file`.
- **52.2**: When Title opens, the card listing is requested once (outside bot mode) rather than waiting for the cursor to reach Continue or Load. Continue is bright when `can_go_on` or `title_has_save` is true, and faint otherwise. Pressing Continue without a waiting game loads the newest `Found::GOOD` save (even if an earlier entry is damaged or of another version) through the same Load path; if pressed while the background listing is in flight, it queues `ASK_LOAD` (`LOOKING`, `Choice::GO_ON`) and either loads the newest good save or forwards the exact Load error (`NO_CARD`, `NOT_FORMATTED`, `NO_SAVE`, `DAMAGED`, `OTHER_VERSION`, etc.).
- **52.3**: Title opens with the cursor on Continue (`1`) when `can_go_on || title_has_save`, else New game (`0`); Pause -> Leave sets `can_go_on = true` before opening `Page::TITLE` so the cursor starts on Continue immediately. When background listing finishes after Title opened, the cursor moves to Continue only if `has_good && !can_go_on && !title_touched && ask == ASK_NOTHING`. Leaving `ASK_LOAD` restores `card_from` (`1` for Continue, `2` for Load). `title_pic_pick_save_place` shows the waiting game's place on Continue when `has_waiting`, else the newest good save's place; on Load it shows the newest good save's place; inside `ASK_LOAD` it shows the picked good save's place.

## 48. The pages before the film
`runtime/core/style.h`, `runtime/core/style.cpp`, `runtime/core/pages.h`, `runtime/core/pages.cpp`, `runtime/ee/game.cpp`; `converter/crates/roomtool/src/style.rs`, `converter/crates/fnvps2/src/style.rs`, `format/style.md`; `converter/crates/corecheck/tests/pages.rs`, `converter/crates/playcheck/tests/menus/pages.rs`, `converter/crates/playcheck/src/console_pages.cpp`.

- **48.1 The words belong to the disc.** Header bytes `52..64` hold `pages_offset` (on 4, 0 with none), `pages` (`0..4`), and `aim_name_offset` (offset of optional short aimed-fire mode name, `< 12` B NUL-terminated ASCII, or 0 when absent). `style_check` checks every page, sentence, and optional aim name before use; version stays 1; Kilnlight writes none. The player's disc carries 3 pages (`fnvps2::style::PAGES`), checked to fit (`<= 2` large lines, `<= 3` small lines).
- **48.2 Each page stands its own time, by the clock.** Shown only after `New game`, before the film (with or without a film), never before `Continue` or `Load`. Counts whole microseconds from clock readings taken before each picture is made and waited for; fades in/out in `1/3 s` inside each page's time; `CROSS`/`START` (released since the page began, after 1 s) ends the current page `1/3 s` later.
- **48.3 The drawing.** Full-screen black quad first (`640 x 448`), then wrapped large (`<= 2` lines) and small (`<= 4` lines) sentences centered inside 544 px, 12 px apart, using style colours times page light.

## 49. Options at the title
`runtime/play/menu.cpp`, `runtime/play/menu_draw.cpp`, `runtime/play/menu_card.cpp`, `runtime/play/play.cpp`, `runtime/ee/game.cpp`; `converter/crates/playcheck/tests/menus/title.rs`, `converter/crates/playcheck/tests/saving.rs`. A player said: "whether the opening film has words under it should follow the switch for subtitles, and that switch has to be in the settings". The switch was in the pause only, and nobody reaches the pause before the first film.

- **49.1 Options is the fourth row of the title.** `title_step`: after New game, Continue and Load. Load stays the third row, where the bot finds it (`bot.cpp` goes down to the second row below the first).
  - CROSS on it opens the page of the pause, over the title: `options_step` and `draw_options` are one page for both, word for word. CIRCLE goes back to the title with the mark on Options; CROSS on Back the same. START goes back to the title too, as it leaves the pause, and turns nothing: on the title START chooses, and to choose there would have turned an option. The button that opened the page, held on, changes nothing, as in every page. The world stands still under it.
  - What is changed there is changed: the words under the film follow the switch from then on; the view follows the page (`player.behind` of the story's state, as R2 and the page in the pause change it).
  - A new game begins with exactly the options that the title showed. For the first game they are the game's already: it stands behind the title, and nothing is begun again. For a new game over one that was begun, `play_again` (`play.cpp`) does what `begin()` in `ee/game.cpp` did, and keeps the view as the other options. Before this law a new game over another began from the first person whatever the page had said, for the view is not in `Options`. After Continue the menus touch nothing; after Load the options of the save come back when it is read. A game left for the title keeps its options there: Leave begins no new menus.
  - The rows end where they ended when there were three, at 288, and grow upwards. The first drawing let them grow downwards: the line "There is no game yet." came to stand under the memory card's word, a dark box over its letters, which `random_presses` found; and the word was drawn over the page of the options, which fills the title from 42 to 418, which `random_presses` found right after. Now the word is not drawn while the options are open at the title, as it is not on the pages of the cards; its time goes on. In the pause the word is drawn as before, inside the page of the options at its top right: with the news SAVING, SAVED, GONE, NO_CARD, NOT_FORMATTED and FULL it covers no letter.
  - The list of saves stands in place of the title's rows, not under them, as before.
  - No save changes its form: nothing in `save.cpp` is touched, and the options are in a save as they were.
  - The errands keep their digests: the bot presses CROSS on the first row of the title and goes down to the third for the saves, and no further; a disc without pages (48) plays as before, and `tools/ends.py` says so.

  What only a person can judge: whether the page of the pause looks right over the title, with the world standing behind it and no darkening at its side, also over the pictures of the title; whether the four rows read well nearer to the name of the game; whether the memory card's word inside the page of the options in the pause is wanted there. `runtime/ee/game.cpp` cannot be compiled here: the lines of `begin()` were read twice. No console has run it.

## 55. Heads of people
The numbers 55.1 to 55.7 belong to the tools for heads drawn by hand and come with them.

### The nets of 404 and 636 triangles
`converter/crates/actor/src/net.rs`, `src/heads/middle.net` and `src/heads/talk.net` (numbers of points only, chosen by `converter/crates/headnet`, whose `choose.rs` has what was asked of each), and `put_net` in `make.rs`; `tests/net.rs`, on a barrel made by formula. Every head of the game's people has the same layout and the same triangles, so one choice of points is drawn once for everybody.

### Hoods, hats and masks before a face
`converter/crates/actor/src/worn.rs`, used by `wrap.rs` for heads that wear a net; the tests are in these two files, on an egg in a hood made by formula. What is worn on a head is filled from its top down to its lowest rim, and a hood's is below the chin: the face lay inside of it.

### The shade around a mouth
`mouth_mask` in `make.rs`, for faces with baked light.

## 58. Who has lost what they wore
`runtime/play/under.cpp`, `dress` in `runtime/ee/game.cpp`; `converter/crates/story/src/under.rs`, `People::stripped` in `gamedata`, `cast` in `fnvps2/src/opening.rs`; `format/under.md`; tests in `playcheck/tests/under.rs`, on the potter of Kilnlight with a coat, a hat and glasses. The clothes of a person of the game cover a body that was cut away beneath them, so there is a body for each way to lack something. It is read when it is needed first, in the pause that the player's own change of clothes makes.

## 59. The window that makes the disc
`converter/crates/fnvps2/src/window.rs`, `window_shown.rs`, `pc.rs`, `output.rs`, `find.rs`, `cache.rs`. The window starts `fnvps2 opening` as a child process with no console of its own, so a disc made from the window is identical to one made from the command line.

**59.1** Choices (`window::command`, `pc::Pace`, `find::check`, `output::prepare`): valid game, output and pace choices produce an `opening` command that `args::parse` accepts with matching fields; invalid game folders, outputs inside a game folder, and stranger files are refused.

**59.2** Cost and warnings (`pc::Pc::warnings`, `pc::Busy::since`, `pc::now`, `output::room_for`, `AT_FIRST` in `window_shown.rs`, `guide.rs`): warnings trigger strictly below 6 GiB total RAM or 5 GiB free RAM (without duplicating the free-RAM warning when total RAM is already below 6 GiB), or on battery; insufficient free disk space is refused before starting; processor busy share is bounded to 0..100 %.

**59.3** Progress and dialog text (`window::Heard`, `window::in_a_box`): `Heard::far()` stays in `0..=1000`, is monotonic even across out-of-order steps or multi-list drops, reaches `1000` on `Ready after ...`, extracts the final path from the ready line even when renamed, and ignores malformed or unrelated lines.

**59.4** Stopping and resuming (`cache::place`, `cache::describe`, `cache::hold`, `cache::Cache`, `output::prepare`, `ends_with_us` / `stop` in `window_shown.rs`): cache placement and key ignore thread count, so stopping under one pace and resuming under another reuses completed entries while cleaning up incomplete `.new` cache files and `.part` image files of our own without touching other files.

## 62. Parts of weapons
`runtime/play/weapon_parts.h`, `runtime/play/weapon_parts.cpp`; design and open choices in [weapon-parts.md](weapon-parts.md); formal model in `proofs/tla/WeaponParts.tla`; tests in `converter/crates/playcheck/tests/weapon_parts.rs`. The pure rules know no console, draw nothing, read no file, and allocate no heap memory.

**62.1** Slots and masks: bit `0` (`1`) is slot 1, bit `1` (`2`) is slot 2, bit `2` (`4`) is slot 3. Valid masks lie in `0..=7`; any value outside `0..=7` is refused without changing state (no silent `& 7`). A part fits a weapon only when it matches a non-zero `WMI1..3` entry and that slot's bit is currently clear.

**62.2** Effect reckoning and order: additive adjustments run first (`MOD_DAMAGE`, `MOD_CLIP`, `MOD_SPREAD`, `MOD_WEIGHT`, `MOD_CONDITION`, `MOD_ZOOM`, `MOD_SPLIT_BEAM` pellet delta, `MOD_REGEN_SECONDS`), then multiplicative ones (`MOD_RATE` × `(1 + A)`, `MOD_PROJECTILE_SPEED` × `A` for non-hitscan, `MOD_SPLIT_BEAM` damage × `1.30` and spread × `B` when `B != 0`). `MOD_EQUIP_TIME` and `MOD_VATS_BONUS` are no-ops. Non-finite inputs/intermediates fall back safely; floors and type bounds clamp `damage >= 0`, `clip_size` in `0..=65535`, `min_spread >= 0`, `weight >= 0`, `max_condition >= 0`, `fire_rate >= 0`, `sight_fov >= 1`, `pellets` in `1..=255`, `projectile_speed >= 0`, and `regen_seconds >= 0.1` when recharging. `MOD_SILENCE` sets `SOUND_SILENT`; `MOD_SUPPRESSOR` sets `SOUND_NORMAL` (open: NVForever maps it to `SOUND_SILENT`). Both select mod shoot sounds when present, falling back to plain when absent, with no distant sound when `WMS1` has only one entry (open). `MOD_CLIP` enables the mod reload animation flag (open).

**62.3** Value and carried weight: `value = min(UINT32_MAX, weapon_value_at_condition + sum(attached_mod_values))`, so weapon wear does not reduce attached part values. Carried weight uses the weapon's weight after `MOD_WEIGHT` reductions, clamped to `>= 0` (open).

**62.4** Scope, night vision, and sway: scoped iff `SCOPE_HAS` is set and either `SCOPE_FROM_MOD` is clear or an attached mod has `MOD_ZOOM`. Night vision is active iff scoped, `SCOPE_NIGHT_VISION` is set, and interior or night (open: exact night hours). Sway radius is `0.5 * max(player_spread, 0) * 5.955 * 1.0 * (attacking ? 1.0 : 0.5)` degrees (open: 0.5 s attacking window).

**62.5** Consumption, hand transfer, and preview: attaching removes 1 unit of the matching `IMOD` item without running scripts, sets the slot bit atomically, and cannot be undone (per the original game); if the bag cannot accommodate splitting a weapon stack, neither the weapon nor the part changes. When one gun from an equipped stack gets a part, the hand (`worn`) moves with the modded gun. `weapon_parts_preview` reports the exact before/after figures and value for a candidate part without mutating any state.

**62.6** Row identity, safe mending, and quick buttons: bag rows are keyed by `(Form, mods, cond_q)` for weapons, so differently modded copies remain distinct when equipped, dropped, stored, traded, or saved. Mending refuses `repaired_cond_q <= target.cond_q` (would waste a donor or create duplicate rows), keeps the target weapon's `mods`, moves the hand (`worn`) with the repaired gun when splitting an equipped stack, and consumes the donor (donor's mods are lost). `weapon_bag_pick_mend_donor` ranks donors in four tiers: (0) plain and not sole-in-hand, (1) plain and sole-in-hand (`loses_hand = 1`), (2) modded and not sole-in-hand (`loses_mods = 1`), (3) modded and sole-in-hand (`loses_mods = 1, loses_hand = 1`), choosing lowest condition within a tier and lowest row index on ties. `weapon_bag_mend` refuses to consume a modded donor unless `confirm_lose_mods` is true and refuses to consume a sole-in-hand donor unless `confirm_lose_hand` is true. Quick buttons match `(Form, mods)` exactly and update a slot's mask in place when the slotted weapon is modified.

**62.7** Conservation: `proofs/tla/WeaponParts.tla` checks that across attach, mend, equip/unequip, drop/take, buy/sell, save, and die/load (including full bag and weapon in hand), no mod part is ever lost or doubled (beyond parts intentionally consumed with a mend donor), bag row count never exceeds capacity, at most one weapon is in hand, and every weapon mask stays in `0..=7`.

## 63. Challenges
`runtime/play/challenges.h`, `runtime/play/challenges.cpp`; design and open choices in [challenges.md](challenges.md); formal model in `proofs/tla/Challenges.tla`; tests in `converter/crates/playcheck/tests/challenges.rs`. The pure rules know no console, draw nothing, read no file, and allocate no heap memory.

**63.1** Player-only deeds and type filters: only the player's deeds count (others' deeds and the player's own death count nothing). Kills (0 `SNAM` victim list, 1 `SNAM` victim/base, 2 `value2 = creature_type + 1`) check weapon skill (`value2` for 0/1/8), weapon anim (`value3 = anim + 1`), and `XNAM` weapon list (open: weapon falls back from last hit to held to fists). Hits (3) check `value2` (0 damage, 1 critical, 2 knockdown, 3 crippled limb), `value1` body part (1 head, 2 torso, 3 left arm, 4 right arm, 5 left leg, 6 right leg; open: codes 3, 5, 6), optional `SNAM` victim, and `value3`/`XNAM`. Map discovery (4) checks `SNAM`/`XNAM`. Item use (5, 9) and acquire (6, 10; open: includes barter/containers, so putting the same item in a box and taking it out counts each time) check `SNAM`/list. Damage dealt (8) accumulates integer thousandths in `frac_milli` (open). Misc stat (11) checks `value1`. Craft (12) checks `SNAM` ingredient. Scripted (13) increments by 1. Type 7 is an unused no-op.

**63.2** Completion, locking, and recurrence: `CHAL_START_DISABLED` ignores all progress until `UnlockChallenge` (`ChallengeLocked` returns `1` iff disabled and not unlocked; open). Threshold `0` completes at `1` (open). Non-recurring stops at `threshold` and ignores further progress; recurring resets `progress = 0` and increments `times_completed` until `RemoveRecurringFromChallenge`. Excess progress in a single step is dropped (open). Each completion increments misc stat 27 ("Challenges Completed") via an iterative worklist (`EventCascade`, no recursion); each challenge completes at most once per external event, so even recurring threshold-`0` stat-`27` chains terminate in at most table size and rewards drain in deterministic table order.

**63.3** Notifications and combat throttle: progress notices queue when crossing a positive multiple of `interval` without completing; completion notices queue on completion. The queue holds 8 entries and keeps at most one notice per challenge; a completion notice is never replaced by a progress notice (only by a later completion). While `in_combat` is true, progress notices are suppressed and queued completion notices pop at most once per `2,500 ms` so no fight is covered by messages.

**63.4** Deferred single-delivery rewards: completing a challenge increments `pending_rewards` without running any script inside a hit or kill; `challenge_pop_reward` drains one pending reward per call only while the player is alive, numbered sequentially (`times_completed - pending_rewards + 1`).

**63.5** Saturation and finite safety: `progress` saturates at `UINT32_MAX`, `times_completed` at `UINT16_MAX`, and `pending_rewards` at `UINT8_MAX` without wrapping. Negative, NaN, or Inf damage counts as `0`.

**63.6** Event-bucketed lookup: `ChallengeDef` entries are sorted by `type` (`0..=13`) with a 15-entry `bucket_start` table so each event inspects only its matching bucket(s) and never scans all 105+ entries. `challenge_table_valid` refuses unsorted arrays or invalid bucket bounds.

**63.7** Reward exactness, notice survival, and stat-27 count across death, save, and load: `proofs/tla/Challenges.tla` checks that across progress, completion, notice delivery, deferred reward execution, dying, saving, and loading, `given[c] + pending[c] = done[c]` always holds (no reward is ever lost or given twice), non-recurring challenges complete at most once, no reward runs while dead, completion notices are never overwritten by progress (`CompletionTold`), and stat-27 moves with every completion (`Stat27Exact`).


## Counterexamples
Found by writing this down. Each has a test that failed first.

| Law | What happened | Now |
|---|---|---|
| 1.1 | Triangles with a corner more than 6,000 units ahead vanished whole: VU1 dropped them at a far plane that the cutter did not know. Eight of the converted rooms are longer than that from corner to corner | no far plane; `coverage_of_large_rooms` |
| 1.3 | Parts at the upper and lower edge of the screen vanished up to a tenth of their reach too early: the normals there are 2.005 long, not 1.8 | 2.01; `a_part_on_the_screen_is_not_left_out` |
| 2.1 | The chain ran over its memory in rooms whose batches change texture often, which the format forbids and nothing checked, or with parts of many batches: 235,340 words where 87,904 were set aside | counted from the files; `chains_fit` |
| 2.1 | `runs_words` first counted each batch once. Parts may share batches, so a valid file wrote past the end | counted a part at a time; `parts_with_the_same_batches` |
| 3.2 | On a step under a low slab that reaches through a wall, the player was pushed through the wall | undone; `a_low_slab_over_a_step_does_not_push_through_a_wall` |
| 8.1 | While the last block of the ring is played, the voice's position is just behind the ring. Such answers were thrown away, so the time stood still for one order | accepted; `a_line_is_heard_whole_when_every_read_ends_in_time` |
| 3.4 | He fell into a gap behind furniture, too narrow for the body, and the next step pushed him out through the wall: in 25 of the first 278 converted rooms he left the world | a fall that ends without room for the body is not taken; `nobody_leaves_a_closed_room` |

## Worth doing
- **Move converted rooms to the origin.** They keep the game's coordinates, up to R = 32,000, where 1.1 is no longer proved and
  the picture and the movement are 0.004 units coarse. Around the origin R would be at most 6,000 for the rooms seen so far.
- Cut sprites like triangles, or fade them out when near.
