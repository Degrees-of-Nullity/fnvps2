// All that lies flat over the picture while a story is played, and what the player does there: talk, boxes, making a character, what is
// shown while walking, the book, containers, pause and title. Knows no console. Every frame: the story is stepped (unless menus_hold),
// menus_told gets all that it wants, menus_step gets the controller, menus_draw writes the quads.
#pragma once
#include "input.h"
#include "keeper.h"
#include "quick.h"
#include "style.h"
#include "story.h"
#include "wmap.h"

enum class Page : uint8_t {
    NONE,
    TITLE, PAUSE, BOOK, CONTAINER, LEARN, PERKS,          // opened by the player or the caller; LEARN: points of a new level are spent; PERKS: one is chosen
    TALK, BOX, NAME, LOOKS, ATTRIBUTES, SKILLS, TRAITS, RECIPES, TRADE, // opened by the story, and closed for it
    LOCK, // opened by the player, as those of the first line
    ENDING, // once per game when an ending quest completes calmly (24.11)
    AIM, // aimed fire, led by aiming.h
    HACK, // terminal hacking minigame (laws 20.7-20.9)
    REST, // sleeping and waiting, led by rest.cpp
    PAGES
};
enum class Choice : uint8_t { NOTHING, NEW_GAME, GO_ON, SAVE, LOAD, LEAVE, SEE_CARD, SEE_SAVES, FORMAT }; // GO_ON: from the title, with the game that is there. After SAVE and
                                                                             // LOAD the page stays, and menus_card tells how it goes. SEE_CARD: what is
                                                                             // on the card that a save would go to; SEE_SAVES: all saves; FORMAT: and saves

enum Ask : uint8_t { ASK_NOTHING, ASK_OPTIONS, ASK_LEAVE, ASK_LOAD, ASK_KEEP, ASK_SAVE, ASK_FORMAT, ASK_RESET }; // Menus::ask in the pause, title, and making: what lies over it; KEEP: in what comes only once; RESET: start over
// So long CROSS and START do nothing to a page that has come, nor before they were up: whoever hurries through a talk has not seen it yet.
constexpr float HEARS = 0.3f;

constexpr uint8_t LOUDNESS = 5; // the usual one
struct Options {
    uint8_t turning;  // 1 to 10; 5 is the usual speed
    bool swapped;     // up and down while looking around
    bool subtitles;   // off: only what no voice says is written
    uint8_t effects, music; // 0 to 10, beside speech: 0 silent, LOUDNESS as loud as they were made, 10 twice that
    bool shake;             // pad vibration (24.4), default on
    bool hints;             // in-fight control hints (24.9), default on
    bool lock;              // hold-L1 target lock (24.6), default on
    uint8_t level;          // of difficulty (24.7), below story::LEVELS
    bool day_night;         // outdoor day and night tint/sky (34.1), default on
};

// Sentences of our own: MenuNote::number of NOTE_TOLD.
enum Told : uint8_t {
    TOLD_NOTHING, TOLD_NO_BOOK, TOLD_NOT_WITH_THIS, TOLD_LOADING, TOLD_EMPTY, TOLD_NO_POINTS, TOLD_NOBODY, TOLD_SHUT, TOLD_OTHER,
    TOLD_BORDER, TOLD_OFF_DISC, TOLD_FULL, // what goes wrong with the world, not with a button: without the heading
    TOLD_BROKEN, TOLD_LAST = TOLD_BROKEN + 6,
    TOLD_FAR, TOLD_WORN, TOLD_USELESS, TOLD_THIN, TOLD_MUCH, TOLD_LOCKED_OUT,
    TOLD_NO_REST, TOLD_NO_REST_AIR, TOLD_NO_REST_FLIES, TOLD_NO_REST_ENEMY, TOLD_NO_REST_BED,
    TOLD_MINE, // a mine and L2: why it is not aimed
    TOLD_NO_WAY_OUT, // of a talk: CIRCLE finds no answer that only ends it
    TOLD_NO_PLACES, TOLD_NO_AID, TOLD_NONE_LEFT, TOLD_LAST_ONE, TOLD_NONE_USABLE, TOLD_TOO_MANY // of what left, right and up bring (24.16, 24.17)
};
struct MenuNote { // something short at the edge
    uint8_t kind;
    story::Form what;
    float number;
};
constexpr uint32_t MENU_LIST = 512, MENU_TEXT = 4096, MENU_LINES = 128, MENU_NOTES = 16, MENU_CHOICES = 32, CHOICE_LINES = 3, SAID_LINES = 3;

struct Menus { // no pointers, nothing allocated
    // --- for the caller to read and to set ---
    Options options;
    bool can_go_on, can_save; // what title and pause offer
    bool title_has_save;      // #184.2: background card list found at least one GOOD save
    bool title_touched;       // #184.3: player moved cursor or pressed decide on Title
    bool title_listing;       // #184.2: Title background card listing is in flight
    uint8_t title_save_pick;  // #184.2: index of newest GOOD save in Title listing
    uint8_t card_from;        // #184.3: Title row that opened ASK_LOAD (1=Continue, 2=Load)
    bool titled;              // the title has its background picture: SHEET_TITLE
    bool title_logo;          // the title has its name picture: SHEET_LOGO (drawn even when titled is false)
    uint16_t title_u, title_v; // texel extent of SHEET_TITLE (0 -> 512, 256)
    uint8_t title_alpha;      // alpha of SHEET_TITLE (0 -> 0x80 opaque; 1..0x80 for fade)
    bool ended;               // closing page (24.11) was shown once in this game
    play::Quick quick;        // what left, right and up bring while one plays; the bag's page sets it

    // --- the menus' own ---
    Choice choice;
    Page own;          // opened by the player; what the story opens lies over it
    story::Form of;    // whose container
    Page page;         // the one that is shown and gets the buttons
    uint16_t visit;    // counts the pages opened, so that a text of the last one is never taken for this one's
    uint16_t revision; // counts changes of tasks
    story::Form talked; // with whom the player talked last
    uint16_t before;   // directions held in the last frame
    float repeat;      // until a held direction counts again; below 0: not before it is pressed anew
    float since;       // seconds since the page, its answers or its question came
    bool up;           // CROSS and START have been up since then
    float refused;     // seconds for which the reason is still shown
    uint8_t why;       // which: menu::Why
    play::CardNews card; // of the memory cards
    float card_left;   // seconds for which that is still shown; while a card is at work: until it is done
    play::CardView cards; // what is on them, for the pages of saving and loading
    uint8_t pick;      // LOAD: which of `cards`
    uint16_t at[2];    // the cursor; the second: of the other side of a container
    uint8_t tab, side, ask; // of the book; of a container: 1 mine; a question asked before something is done
    uint8_t part;      // of a long response
    uint16_t scroll;   // lines of the long text above the first one shown
    bool again;        // the page is over, the same one may follow
    bool pressed;      // a button of a box; it closes after the story had a frame to ask for it
    bool choosing, small_letters, female;
    bool offered;      // the name is one that nobody has written
    bool list_cut;     // there was more than the list can hold
    uint32_t said;     // which response is shown
    float whole;       // seconds that it takes
    float weight;      // of what the player carries
    char name[32];
    uint8_t draft[14]; // attributes, or points added to skills
    uint16_t total;    // points to give, or how many may be chosen
    uint16_t list[MENU_LIST], list_count, list_mine; // forms, buttons or skills; from list_mine on: the player's
    uint8_t chosen[MENU_LIST];
    uint16_t amount[MENU_LIST]; // of a trade: how many of each change sides
    int balance;                // of that trade: what the player gets for it; below 0: pays
    struct Hours { // of the page REST
        bool sleeps, goes;       // set by who opens it; they go by
        uint8_t asked, left, gone;
        float next;              // seconds until the next one
    } hours;
    story::LockWork lock;
    uint8_t still;              // of a lock: what was held when its page came, and does nothing until it is let go. 1: the button, 2: a direction
    float lock_left;            // seconds until the page goes when the lock is open or the pins are gone
    struct Hack {
        enum Phase : uint8_t { GUESSING, OPENED, LOCKED_OUT };
        enum Status : uint8_t { READY, DENIED, DUD_GONE, RESTORED };
        uint8_t words[20];
        uint8_t count, secret, level, attempts;
        uint8_t phase, status, brackets, used;
        uint8_t hist_word[4], hist_like[4];
        uint8_t hist_count, last_like;
        uint32_t removed, rng;
        float left;
    } hack;
    MenuNote note[MENU_NOTES]; // the first one is shown
    uint8_t notes;
    uint16_t note_visit;
    float note_age;
    bool quiet;               // told from outside: no words over the picture but whose health it is; notes wait
    float hint_rests; // seconds until the last hint of the story may be shown again
    story::Form hint;

    // Texts broken into lines, kept until they change: drawing finds them out of date and renews them.
    struct Long {
        uint32_t key[2];
        uint16_t lines, shown; // shown: how many have room on the page
        bool cut;
        Line line[MENU_LINES];
        char text[MENU_TEXT];
    };
    struct Choices {
        uint32_t key;
        uint8_t lines[MENU_CHOICES];
        Line line[MENU_CHOICES][CHOICE_LINES];
    };
    struct Passing { // said by somebody in passing
        uint32_t key[2];
        uint8_t lines;
        Line line[SAID_LINES];
    };
    mutable Long text;
    mutable Choices choices;
    mutable Passing passing[2];
    mutable struct Rest { float health, at; } rest; // the health shown last, and since when nothing happened to it: of `since`
    mutable uint32_t breaks; // texts broken so far, for the tests
};

struct AimSheet { // of aimed fire, for the page AIM and while the shots leave
    float points, all, reserved; // action points; all 0: there is no aimed fire
    const char *name;            // of the enemy; null: none is chosen yet
    float health;                // of it, 0 to 1
    struct Part {
        const char *name;
        uint8_t chance, queued;  // percent, 0: it cannot be hit; shots
        uint8_t whole;           // percent: its condition, 0 is broken
    } part[8];
    uint8_t parts, at;
    int left;                    // rounds that are not queued
    bool can_go;                 // something is queued
    enum Kind : uint8_t { SHOTS, BLOWS, THROWS } kind;
    float special_times, special_cost; // of the special blow: the damage, and action points; 0: there is none for this player
    bool special_fells;          // and who is struck staggers
    const char *does;            // what the chosen part does when it breaks; null: nothing
    float burst[2];              // of what is thrown and bursts: seconds until it goes off (0: when it lands), reach in metres; reach 0: it does not burst
    bool near;                   // the player stands within that reach of the chosen enemy
};
struct Hud { // what only the caller knows
    const char *name, *verb; // of what the player looks at and what CROSS does with it; null: nothing
    bool useless;            // CROSS does nothing with it: no sign of the button before the words
    float yaw;               // where the player looks: radians, anticlockwise from +x, which is east
    struct Mark { float yaw; uint8_t kind; } marks[12]; // MarkKind
    int mark_count;
    int rounds, spare;       // of the weapon in hand; -1: none
    int known;               // of who sneaks: 1 nobody is there who minds, and then as story::Knows and one; 0: does not sneak
    bool sight;              // draw the cross
    bool away;               // nothing but what is said: the story leads the eyes
    float hurt;              // 0 to 1, just hit
    float hurt_dir[2];       // unit (x, y) in world space toward the blow's source (24.1)
    bool hurt_has_dir;       // false: sourceless harm, all four edges equal
    const char *hit_name;    // living name of last person hit by the player (24.2); null: none
    float hit_health;        // 0 to 1
    bool hit_dead;           // true when killed (bar empty)
    bool hit_anatomy;        // show HP and DT under hit bar (21.41, POINT_SEE_HEALTH)
    float hit_hp, hit_dt;    // current health and effective DT (armour + actor)
    uint8_t hit_tag;         // bit 0: critical, bit 1: from hiding (24.3), bit 2: a limb broke (21.23)
    uint8_t hit_limb;        // story::LIMB_FIRST..LIMB_LAST, or 0x80 | broken-bitmask for multi-limb blasts; 0: unknown (#192.1, #214)
    uint8_t hit_tag_fade;    // 0: opaque, 1..255: fade out in the last 0.3 s (#192.1)
    uint8_t fight_hint;      // 0: none, 1..6: hint row + 1 (24.9)
    bool fights;             // somebody fights the player
    bool locked;             // true while hold-L1 target lock holds an enemy (24.6)
    uint8_t sneak;           // 0: hidden/off, 1..4: Hidden, Detected, Caution, Danger (24.10)
    uint8_t walks;           // 0: nothing, 1: walking (R3), 2: running again, for a moment (37.3)
    const WmapView *map;     // transient metadata while TAB_MAP is open (0 B stored in Menus); null otherwise
    float map_px, map_py;    // player's outdoor coordinates (or exit door's) when Book is open
    float map_gx, map_gy;    // active quest target's outdoor coordinates
    uint8_t map_has_pos, map_has_goal;
    AimSheet aim;
};
enum MarkKind : uint8_t { MARK_TASK, MARK_ENEMY, MARK_DOOR, MARK_BESIDES }; // TASK: the next thing to do, one at most; BESIDES: what else the followed task asks for

void menus_start(Menus &m);
// Only the pages of the first line of Page; NONE closes what the player had open.
void menus_open(Menus &m, Page page, story::Form of = 0);
// Intercepts locked hackable terminals for Page::HACK or lockout refusal before calling Story::activate (laws 20.6-20.9).
bool menus_activate(Menus &m, story::Story &s, story::Form f, story::Form by);
// Every Wanted of the story. A container or a dead body that the player used opens by itself.
void menus_told(Menus &m, const story::Story &s, const story::Wanted &w);
// True: the player neither walks nor looks around now, nor does a button pressed in this frame mean anything outside.
bool menus_step(Menus &m, story::Story &s, const Input &in, float seconds);
// Whether CROSS and START count now: in the world, too, a page that has just gone is not meant by them.
inline bool menus_hears(const Menus &m) { return m.up && m.since >= HEARS; }
// Whether CROSS uses `what` in the world: whoever has just been talked with is left alone for longer, or a hurried goodbye begins the talk again.
constexpr float RESTS = 1.5f;
inline bool menus_uses(const Menus &m, story::Form what) { return menus_hears(m) && (!what || what != m.talked || m.since >= RESTS); }
// True: the world stands still, do not call Story::tick. A page of the story halts what must halt by itself and needs the ticks.
bool menus_hold(const Menus &m);
// While LOOKS is up, the look that is chosen there instead.
void menus_looks(const Menus &m, story::Form &race, bool &female);
// How saving and loading go. While they do, nothing of the kind can be chosen; the title and, while loading, the pause wait for the end.
void menus_card(Menus &m, play::CardNews news, const play::CardView &cards = {});
// #184.2/#184.3: result of the Title background card listing.
void menus_title_saves(Menus &m, bool has_good, uint8_t best_pick);
// The player has died and is back at a moment: the last save made by hand, or one that was kept without being asked.
void menus_died(Menus &m, const story::Story &s, story::Form place, bool by_hand);
bool menus_says_died(const Menus &m); // just now
void menus_tell(Menus &m, const story::Story &s, Told what); // one of our own sentences at the edge; not again while it is there
void menus_refuse_mine(Menus &m, const story::Story &s, uint16_t where); // TOLD_MINE, with where an old mine lies (0: none)
// What was chosen in title or pause since the last call.
Choice menus_choice(Menus &m);
void menus_heavy(Menus &m, const story::Story &s); // the player has begun to carry too much
// Says in a line why something that the player pressed for cannot be: menu::Told.
void menus_refuse(Menus &m, const story::Story &s, int told);
// What heals most without wasting much: what a sensible player would choose for up (24.17); the bot does. 0: nothing is there, or needed.
story::Form menus_cure(const story::Story &s);
// Hurt so much that something to take would help.
bool menus_wounded(const story::Story &s);
// What up does with the thing that was chosen for it (24.17): takes it, or why not. LAST: a recipe that everybody can make takes it, so a task may ask for it.
enum class Up : uint8_t { TAKES, NONE_LEFT, WELL, LAST, TOO_MANY };
Up menus_up(const story::Story &s, story::Form aid);
// Whether its sign is shown: when it would help now.
bool menus_up_shown(const story::Story &s, story::Form aid, bool fights);
// The medicine for one limb, or with 0 for all of them; 0: there is none that would help.
story::Form menus_splint(const story::Story &s, int limb);
void menus_draw(const Menus &m, const story::Story &s, const Hud &hud, const StyleHeader &style, Quads &q);
