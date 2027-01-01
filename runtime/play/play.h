// The game while a story is played, one step for each picture: the player walks, looks, uses things and talks; the rules
// (runtime/story) are told what happened, and what they want is done. No console in it: what needs one, a room from the
// disc or a sound, is asked for in Game.
#pragma once
#include "behind.h"
#include "battle.h"
#include "notice.h"
#include "aiming.h"
#include "around.h"
#include "daylight.h"
#include "glow.h"
#include "hints.h"
#include "input.h"
#include "lock_on.h"
#include "land.h"
#include "life.h"
#include "loose.h"
#include "menu.h"
#include "pack.h"
#include "people.h"
#include "sever.h"
#include "terrain.h"
#include "shake.h"

namespace play {

struct Heard {
    enum Kind : uint8_t { LINE, HUSH } kind;
    story::Form who;  // at whom; 0: everywhere
    uint32_t clip;    // in SPEECH.DAT, or NO_CLIP
    float at[3];
};
constexpr int HEARD = 24, HAPPENS = 32, HERE = 1280, TRIGGERS = 64, SOLIDS = 64, DOORS = 128, HIT_TARGETS = 12;

struct Trigger {
    story::Form form;
    uint16_t inside;  // bit 0: the player; the others: everybody in People::list
};
struct Solid {        // a thing of the cast that stands in the way: doors within the room, and what a script can switch
    story::Form form;
    float open;       // of a door: 0 to 1, on its way
    bool shuts;       // it closes behind who opened it
    float low[3], high[3]; // in its own space
};

struct Eyes {         // what a package of the player's own does with them
    story::Form package;
    const story::Sight *sight; // null: the player looks for themself
    float age, mix;            // seconds; from 0 to 1 away from what was seen before
    float at[3], turn[4], was_at[3], was_turn[4]; // from the feet
};

struct Noisy {        // what noises.cpp remembers from step to step
    uint32_t random, foot, hits; // hits: heard since the last step
    float idles[PEOPLE], strode[PEOPLE], stood[PEOPLE][2]; // seconds until it is heard by itself; units since its last step
    uint8_t feet[PEOPLE];
    story::Form who[PEOPLE], box;
    Page page;
    uint16_t visit, at[2];
    uint8_t tab, side;
    uint8_t vats_state, vats_enemy, vats_part, vats_queued;
    uint16_t vats_note;
    float vats_pulse;
};

struct Cross {          // the ways of the d-pad while L1 is held and a gun is out: they aim, and do nothing else (law 37.2)
    uint16_t live;      // those that aim in this step: held, under L1, with the gun out
    uint16_t fresh;     // of them, those that went down in this step
    float since[4];     // seconds each has been held: up, down, left, right
};

struct CrossEnemy {     // #192.2: living enemy under the cross with throttled sight check (display-only)
    story::Form who;    // last nearest enemy candidate under the cross
    uint8_t seen;       // whether line of sight was free on last ray
    uint8_t rays;       // count of sight rays cast mod 256 (for tests)
    float ray_wait;     // seconds until next sight ray (0.1 s)
};

struct Game {
    story::Story story;
    Menus menus;
    Hud hud;

    // What is loaded.
    const RoomHeader *room;
    const PackHeader *pack;       // null: nobody and nothing
    const ModelHeader *models;    // of the pack; null: none
    uint16_t number;              // of the room on the disc
    Ways ways;
    Glow glow;
    Seen seen;
    uint16_t here[HERE];          // places in the table PLACED: every thing of the story in this room
    int here_count;
    Trigger triggers[TRIGGERS];
    int trigger_count;
    Solid solids[SOLIDS];
    int solid_count;
    uint16_t doors[DOORS];        // the same of all doors of the disc that lead to another place on it
    int door_count;
    // Of those in this room: the same of the one on their other side, through which one comes in here, and the area of the walking map before it (WAYS_NONE: none is known).
    uint16_t pairs[DOORS], areas[DOORS];
    // Cached script-inferred targets for the last targetless ON_HIT/ON_HIT_WITH goal (signs.cpp).
    story::Form hit_quest;
    uint16_t hit_goal_num, hit_count;
    story::Form hit_forms[HIT_TARGETS];
    int32_t hit_vars[HIT_TARGETS]; // variable index in Story::variables, or -1
    char label[64]; // Hud::verb, when it is put together

    Player me;
    Eyes eyes;
    const Land *land;             // outdoors in pieces: which one is drawn (`room`); null: the room is all there is
    DayFade day_fade;             // outdoor rest/wait dark fade (law 34.3)
    Behind behind;
    const ActorHeader *hands;     // the player's arms before the own eyes (hands.h); null: the weapon is held by nobody
    float stood[3];               // where the player stood before sitting down
    float walked;                 // since the last step was heard
    Noisy noisy;
    float pace;                   // units a second that the player went by themself in the last step
    float weighed_in;             // seconds until that is looked at again
    bool heavy;                   // the player carries too much to run
    bool walking = false;         // R3: walking, as with a stick pushed half way (law 37.3). Of this game only: in no save
    bool ending_won;              // refreshed every 8th step and on load/arrive/revert
    bool gathers;                 // a thing has changed: find out again what is here
    bool loose;                   // the room's picture may show what is gone, or not what is there: play_loose
    People people;
    SeverState sever;
    Battle battle;
    const AimHeader *aims;        // for aimed fire (aimed.h); null: the disc has none. Of the outside, for every game
    Aiming aiming;
    Shake shake;
    FightHints hints;
    Lock lock;
    Cross cross;                  // the cross while L1 is held and a gun is out: it aims (law 37.2)
    CrossEnemy cross_enemy;       // #192.2: display-only enemy under the cross (0 impact on Battle::rays/digests)
    float said_running = 0.0f;    // seconds the short line still says that it runs again
    Life life;
    story::Form aim;              // what the player looks at and can use; 0: nothing
    story::Form used;             // what the player used in the last step
    story::Form talker;           // who speaks with the player, or last did
    float mouth;                  // told by the outside: how loud the line is now, 0 to 1
    float voice_left;             // told by the outside before each step: how many seconds of the line's recording are still to be heard; 0: none (39.1)

    // To be done by the outside.
    bool travels;                 // the room `to_room` is to be loaded, then play_arrive
    story::Form to;               // a place
    uint16_t to_room;
    float arrival[3], arrival_yaw, arrival_pitch;
    bool resumes;                 // comes back to a moment, and does not arrive (play_resume)
    Heard heard[HEARD];           // of the last step
    int heard_count;
    Happening happens[HAPPENS];   // the same for sounds
    int happen_count;
    bool save;                    // the next calm moment is one to come back to (keep.cpp)
    uint32_t keeps;               // how often one was kept
    bool by_hand;                 // that is what the player saved, or loaded
    bool again;                   // the next one is only that one once more: the player has just come back to it
    void *kept;                   // the story as it was then
    float dying, dark;            // seconds since the player died; until the picture is clear again
    float calm_since;             // seconds calm after an ending quest was won (24.11)
    uint32_t deaths;

    uint32_t taken_back;          // steps of the player that were undone at the end of the land that is there
    uint32_t steps, lost;         // lost: things and sounds left out because a list was full
};

// A new game. `memory`: play_needs(file) bytes on 16. Afterwards the first room is to be loaded.
inline uint32_t play_needs(const story::Header *file) { return 2 * story::Story::needs(file); }
// The same, but the story is only laid out as it is before a new game, and nobody goes anywhere yet.
void play_open(Game &, const story::Header *, void *memory);
// Goes on with a state of the story that was read: the player stands there, and what had begun does not begin again.
void play_resume(Game &, const float at[3], float yaw, float pitch);
void play_begin(Game &, const story::Header *file, void *memory);
// A new game over one that was begun (49.1): the same, and then exactly the options that the title showed are the game's again, the view
// among them. Afterwards the first room is to be loaded.
void play_again(Game &, Menus &m, const story::Header *file, void *memory);
// The room `to_room` is there. The files stay where they are until the next call. Without ways in the pack people go straight on.
// `memory`: ways_needs(pack_ways(pack)) bytes on 16, for as long. `land`: outdoors `room` is the piece of it that is drawn.
void play_arrive(Game &, const RoomHeader *room, const PackHeader *pack, void *memory, const Land *land = nullptr);
// The player goes to a place, through a door or by a script. False: it is not on the disc.
bool play_go(Game &, story::Form place, const float at[3], float yaw);
// Another piece of the same land is drawn from now on: the player and everybody else stay where they are.
void play_ground(Game &, const RoomHeader *room);
// The player's body, one for each look that can be chosen (play_look counts them): after every play_arrive, and when the look has changed.
// The files stay where they are until the next call. Null: there is none. `hands`: what actor_hands() found, which passed hands_check().
void play_dress(Game &, const ActorHeader *file, const ActorHeader *hands = nullptr);
int play_look(const Game &);
// Takes out of the picture of the room what the story says is gone, and puts back what is there again. Whenever `loose` is set, before
// the next picture; `picture` is of the same room. It is all found out anew: nothing is remembered of what was hidden before.
void play_loose(Game &, const RoomPicture &picture, LandTable *land = nullptr); // `land`: the new land beside it; whenever another table of it is drawn, too
// One picture. Does nothing while `travels`.
void play_step(Game &, const Input &, float seconds);
void play_show(Game &, Scene &, const StyleHeader &style);

// A number made of what the story has come to: stages, goals, belongings, who is where and in which state. No times, no places
// between, no doors that somebody passed, nothing that chance takes in a fight: however fast it is played, the same deeds make the same number. For tests.
uint32_t play_digest(const Game &);

// --- for people.cpp and tests ---
inline const story::Placed &placed(const Game &g, story::Form f) { return story::table<story::Placed>(g.story.file, story::PLACED)[g.story.index(f)]; }
inline story::Form player(const Game &g) { return story::table<story::Form>(g.story.file, story::KNOWN)[story::PLAYER]; }
// The number of the room file that holds a place, or NO_ROOM.
uint16_t room_of(const Game &, story::Form place);
// Outdoors, for somebody of the square `place`: the square where the feet are. Else, and where the story has none: `place`.
story::Form square_at(const Game &, story::Form place, const float feet[3]);
// The story counts angles clockwise from +y, walking anticlockwise from +x. The same both ways.
inline float turned(float yaw) { return 1.57079633f - yaw; }
// Whether what is solid around a place is in memory. Whoever is where it is not waits there.
inline bool ground(const Game &g, const float at[3]) { return !g.land || land_ground(*g.land, at); }
// The nearest door here that leads to that place; else one that leads outdoors; else 0.
story::Form door_to(const Game &, story::Form place, const float from[3], uint16_t area = WAYS_NONE);
// --- look.cpp: what is under the cross ---
story::Form look_for(const Game &); // 0: nothing that one can touch
// What CROSS does with it, where a door leads, what a lock asks for: null, or words that may stand in `into`.
const char *verb(const Game &, story::Form, char *into, uint32_t size);
bool useless(const Game &, story::Form); // CROSS does nothing with it: the words only say why
inline story::Form seat_of(const Game &g) { return g.story.persons[0].seat; } // the player's
bool taken(const Game &, story::Form seat); // by somebody else
// --- signs.cpp: the way to what is asked for ---
void doors_find(Game &); // Game::doors, once for a story
void doors_here(Game &); // Game::pairs and ::areas, for another room
inline bool far_from(uint16_t area, uint16_t other) { return area != WAYS_NONE && other != WAYS_NONE && area != other; } // no way between them
uint16_t area_at(const Game &, const float at[3]); // of the walking map; WAYS_NONE: it is far from there
// The door in the room of number `room` with which the shortest way from `from` to a point in another room begins: through as few doors as can be,
// and through a lock only when there is no other way. 0: it is in this room, or no way leads there; `way` then is 1e30 and more.
story::Form first_door(const Game &, uint16_t room, const float from[3], uint16_t to_room, const float to[3], float *way = nullptr);
// The task that is followed: the one chosen in the book or by a script while it has something to do, else the first that has. 0: none.
story::Form followed(const story::Story &);
void follow(story::Story &, story::Form quest); // unless one is followed that is not over
int next_goal(const story::Story &, story::Form quest); // the number of what must be done next in it; -1: nothing
// Whether a script's ON_HIT/ON_HIT_WITH block completes this goal; `flag` receives the own variable tested against 0 (or -1).
bool hits_goal(const story::Story &, const story::Script &, story::Form quest, uint16_t number, int &flag);
void marks_find(Game &); // the marks of the compass
bool ending_check(const story::Story &); // 24.11: 00104EAE or 0015EC5B completed without failing
bool hints_vats_possible(Game &); // 24.9: not before the lock is learned, which waits for F2
// A closed door in the way of who goes from `from` in the direction `way`, within `far`. Null: none.
Solid *door_ahead(Game &, const float from[3], const float way[2], float far);
// The player goes or runs, for whoever listens and for a shot. Who sneaks is slower, and runs at less.
inline float sneak_speed(const Game &g) { return story::table<float>(g.story.file, story::SETTINGS)[story::SNEAK_SPEED]; }
constexpr float PLAYER_WALKS = 86.8f; // as measured in the game (the reference engine, physics.md 6.3)
// By how much the player is slower than who runs upright.
float limb_speed(const Game &, story::Form who); // limbs.h
inline float slowness(const Game &g) { return (g.heavy ? PLAYER_WALKS / PLAYER_SPEED : 1) * (g.me.low ? sneak_speed(g) : 1) * limb_speed(g, player(g)); }
inline bool moves(const Game &g) { return g.pace > 10; }
inline bool runs(const Game &g) { return g.pace > 0.6f * PLAYER_SPEED * (g.me.low ? sneak_speed(g) : 1); }
// What the player sees, and where from.
Camera camera_of(const Game &);
// Where the picture is seen from, and where the player's own eyes are.
void eye_of(const Game &, float eye[3]);
void head_of(const Game &, float eye[3]);
// How a door stands that is on its way, or anything else in Game::solids.
Frame frame_of(const Game &, const Solid &);
// How something with these angles of the story stands.
Frame standing(const float at[3], const float turn[3]);
void hear_line(Game &, Heard::Kind, story::Form who, uint32_t clip);
// Something is heard. `what`: a number of a form, or a body's. `at`: null: at the player. `on`, `normal`: of HITS.
void happens(Game &, Cue, uint32_t what, const float *at, uint32_t on = 0, const float *normal = nullptr);
uint32_t number_of(const Game &, story::Form);           // the form's in the game
uint32_t number_of_kind(const Game &, story::Form placed); // and that of what it is one of
uint32_t number_of_body(const Game &, story::Form who);
There things_there(const Game &);                       // for what they let be heard by themselves
Hears music_here(const Game &, bool spoken);            // where the player is, for the music
bool is_creature(const Game &, story::Form who);
void noises_told(Game &, const story::Wanted &); // everything that the story wants
void noises_step(Game &, const Input &, float seconds, bool stands_still); // what follows from how everybody moves, and the menus' clicks
// How far a part of the cast's models reaches in each direction, in its own space. False: it shows nothing.
bool part_bounds(const ModelHeader *, uint32_t part, float low[3], float high[3]);
// The way from `eye` to a point is free of walls, but for the last `spare` of it.
bool free_way(const Game &, const float *eye, const float *to, float spare);
bool hits_walker(const Game &, const float *from, const float *to, story::Form skip); // whether somebody stands between; not the player
// Keeps the story when there is a good moment, and goes back to the last one when the player has died.
void keep_step(Game &, float seconds);
void keep_now(Game &);         // the player saves: from now on this is the moment to come back to, if it is a calm one
float keep_dark(const Game &); // 1: nothing is seen
bool minds_me(const Game &, const Walker &); // fights the player, or would
void minds_hour(Game &, float seconds);
// --- rest.cpp: sleeping and waiting ---
void rest_ask(Game &);                          // the player wants to: the page, or a line that says why not
Told rest_refused(const Game &, bool sleeps);   // TOLD_NOTHING: it may be
bool rest_in_bed(const Game &);                 // the player lies
void rest_step(Game &, float seconds);          // the page's hours go by
const Foe *minds_of(const Game &, story::Form who); // null: is not here

// Stack-backed extra actor-point cache slots active during play_step (0 B .bss).
struct StrikeCache {
    alignas(16) float at[2][ACTOR_POINTS][4];
    const void *of[2] = {};
    StrikeCache *prev = nullptr;
    StrikeCache();
    ~StrikeCache();
};

} // namespace play
