// The rules of play: quests, scripts, talk, belongings. Knows no console, no picture and no sound: it is told what happens
// (somebody was touched, a line was chosen, time passed) and says what it wants done (Wanted). See format/story.md.
#pragma once
#include "file.h"
#include "lock.h"

namespace story {

// Actor values, by their numbers in scripts.
enum Value : uint8_t {
    AGGRESSION, CONFIDENCE, STRENGTH = 5, PERCEPTION, ENDURANCE, CHARISMA, INTELLIGENCE, AGILITY, LUCK, ACTION_POINTS, CARRY_WEIGHT, CRITICAL = 14, HEALTH = 16, RESISTANCE = 18,
    SPEED = 21, KARMA = 23, EXPERIENCE = 24, LIMB_FIRST = 25, LIMB_LAST = 31, BARTER = 32, NOBODYS = 33, EXPLOSIVES = 35, LOCKPICK = 36, MEDICINE = 37, REPAIR = 39, SCIENCE = 40, SNEAK = 42, SPEECH = 43, SURVIVAL = 44, SKILL_LAST = 45,
    INVISIBLE = 48, CHAMELEON = 49, NIGHT_EYE = 50, ASSISTANCE = 57, THRESHOLD = 76, VALUES_COUNT = 77
};
enum Limb : uint8_t { HEAD = 1, TRUNK = 2, LEFT_ARM = 4, RIGHT_ARM = 8, LEFT_LEG = 16, RIGHT_LEG = 32, INNER = 64 }; // a bit for each condition from LIMB_FIRST on
constexpr int STATS_COUNT = 43, STAT_MADE = 32; // the last: how many things were made
enum Menu : uint16_t { NO_MENU = 0, BOX_MENU = 1001, TALK_MENU = 1009, RACE_MENU = 1036, SKILL_MENU = 1048, NAME_MENU = 1051, SPECIAL_MENU = 1074, BARTER_MENU = 1053, RECIPE_MENU = 1077, TRAIT_MENU = 1084 };

enum class Do : uint8_t {
    NOTHING,
    SPEAK,      // who says the response `number` of line `what`; clip, seconds
    HUSH,       // who stops speaking
    TALK,       // a conversation with who begins; TALK_OVER: it ends
    TALK_OVER,
    ANSWERS,    // the player may choose now: Story::state->talk
    MENU,       // the menu `number` opens
    BOX,        // a message with buttons, or a short note: what = message
    CHANGED,    // who was moved, shown, hidden, opened, locked
    FADE,       // what begins; FADE_OFF: it is taken off
    FADE_OFF,
    USED,       // what was activated by who in the ordinary way: a door leads on, a container opens, a seat is taken
    SOUND,      // what, at who (0: everywhere)
    ACT,        // who makes the movement what
    LOOK,       // who looks at what (0: no longer)
    PLAN,       // who has the package what now
    FIGHT,      // who attacks what; PEACE: no longer
    PEACE,
    DIED,       // who, killed by what
    ROSE,       // who lives again
    BELONGINGS, // of who changed: `number` of what more or fewer; `seconds` not 0: who had it used it up
    GOAL,       // `number` of quest what is shown or done
    QUEST,      // what began, was completed or failed: number = its flags
    GAINED,     // number: experience
    CONTROLS,   // number: what the player may not do now
    TRAVEL,     // the player is to be in the place what
    KEEP,       // a good moment to save
    LEVEL,      // number: the level that the player has reached
    NOTE,       // the player got the note what
    HABIT,      // the player has the habit what from now on
    FULL        // a list is full, and nothing was done: `what` a Full. FULL_THINGS: who got nothing. FULL_GROUND: a pile near by has gone for another
};
enum Full : uint16_t { FULL_THINGS, FULL_CHANGES, FULL_PICKS, FULL_GROUND };
struct Wanted {
    Do what_to_do;
    uint8_t zero;
    Form who, what;
    uint16_t line;
    float number, seconds;
    uint32_t clip;
};

// --- what changes while playing, as it lies in memory and in a saved game: SAVE_VERSION of play/save.h rises with every change ---
enum QuestState : uint8_t { RUNNING = 1, COMPLETED = 2, FAILED = 4 };
struct QuestNow {
    uint8_t flags, zero;
    uint16_t stage; // the highest one done
    float delay;    // below 0: the file's
    float since, since_menu;
};
enum GoalState : uint8_t { GOAL_SHOWN = 1, GOAL_DONE = 2 };

enum PlacedState : uint16_t {
    OFF = 1, GONE = 2, DEAD = 4, LOCKED = 8, OPEN = 16, BROKEN = 32, HAS_OWN = 64, GHOST = 128, HELD = 256, ASLEEP = 512, UNDYING = 1024, TALKED = 2048,
    MATE = 4096, ALERT = 8192, TOLD_LOAD = 16384, HACK_LOCKED = 32768,
    PICTURE = 7 * GHOST // of what is nobody, in place of what only somebody can be: which of its pictures it has, 0 for the model's own
};
struct PlacedNow {
    uint16_t flags;
    Form place;
    float at[3], yaw;
};
enum Knows : uint8_t { NOT_ASKED, KNOWS_NOT, SUSPECTS, KNOWS }; // the first: it does not matter to them, nobody has worked it out
struct PersonNow { // everybody who is placed somewhere, and the player first
    Form placed;
    Form package, ordered; // chosen from the own list; given by a script
    Form enemy, seat;
    uint16_t away;         // seconds on the way while nobody sees it; kept by the outside
    Form done;             // the package that is done; 0: not yet
    Form struck;           // whom it hit last; 0: nobody yet
    uint8_t near, knows;   // near: among those who walk about where the player is; knows: Knows, of the player. Both kept by the outside
    uint8_t zero[2];       // zero[0]: limb gone bits 0..=5 + bit 6 whole_from_torso; zero[1]: bits 0..=3 killing blow limb (0=-1, 1..=15=loc 0..=14), bits 4..=7 reserved (4 bits)
    float damage;          // to the health
    float next_look;       // seconds until it looks for a new package
};
// Bit mapping for PersonNow::zero[0] (laws 21.32, 21.35, 21.36).
constexpr uint8_t LIMB_MASK_TORSO = 1u << 0;       // loc 0
constexpr uint8_t LIMB_MASK_HEAD = 1u << 1;        // loc 1
constexpr uint8_t LIMB_MASK_L_ARM = 1u << 2;       // loc 3
constexpr uint8_t LIMB_MASK_R_ARM = 1u << 3;       // loc 5
constexpr uint8_t LIMB_MASK_L_LEG = 1u << 4;       // loc 7
constexpr uint8_t LIMB_MASK_R_LEG = 1u << 5;       // loc 10
constexpr uint8_t LIMB_WHOLE_FROM_TORSO = 1u << 6; // torso explosion took whole body
constexpr uint8_t LIMB_KILL_LOC_MASK = 0x0fu;      // zero[1] bits 0..=3; 0 means unknown/-1/old save
inline uint8_t limb_loc_bit(int loc) {
    switch (loc) {
    case 0: return LIMB_MASK_TORSO;
    case 1: return LIMB_MASK_HEAD;
    case 3: return LIMB_MASK_L_ARM;
    case 5: return LIMB_MASK_R_ARM;
    case 7: return LIMB_MASK_L_LEG;
    case 10: return LIMB_MASK_R_LEG;
    default: return 0; // {2,4,6,8,9,11..14} return 0 (law 21.32)
    }
}
struct ValueNow { // values of others than the player that a script changed
    Form who;
    uint16_t value;
    float base, change; // base below -9000: the file's
};
struct RankNow { Form who, faction; int16_t rank, zero; }; // rank -1: no member
struct Held { // things of somebody whose belongings have changed (HAS_OWN)
    Form who, item;
    uint16_t count;
    uint8_t worn;
    uint8_t loaded; // a weapon of the player's: rounds in it, and one; 0: nobody has loaded it yet, it is full. Of somebody else FALLEN, or 0
};
struct Player {
    char name[32];
    Form race;
    uint8_t female, hardcore, level, sneaks, armed, points; // sneaks, armed: told by the outside; points: of new levels, for skills, not spent yet
    uint8_t tags[4];         // actor values of the skills learned best; 0: none
    uint16_t held_controls;  // walking, wrist computer, fighting, changing the view, looking, names of things, sneaking
    uint8_t behind;          // 1: the player wants to be seen from behind
    uint8_t choices;         // perks of new levels, not chosen yet
    float base[VALUES_COUNT], change[VALUES_COUNT], damage[VALUES_COUNT];
    float stats[STATS_COUNT];
    float experience, karma;
};
constexpr uint8_t FALLEN = 255;
constexpr int LINES_MOST = 12; // of a talk between two people: none goes on for ever
enum How : uint8_t { IN_PASSING, ASKED, TALKING }; // a script waits for its end; or two people talk with each other, and what it leads to follows
struct Speech { // a line outside a conversation with the player
    Form who, to, topic;
    uint16_t line;
    uint8_t response, how;
    uint16_t before; // how many lines of this talk came before
    float left;
    Form earlier[LINES_MOST]; // and of which topics
};
struct Answer {
    Form topic;
    uint16_t line;
    uint8_t dark, ends;
    uint16_t zero;
};
constexpr int LEVELS_PER_PERK = 2;
constexpr uint8_t LEVELS = 5, USUAL_LEVEL = 2; // of difficulty, as scripts count them: 0 very easy, 4 very hard
constexpr int POINTS_PER_LEVEL = 10; // and half of the intelligence, of which 9 count; the half point of an odd one comes with every second level
constexpr int SPEECHES = 8, ANSWERS = 14, BOXES = 8, FADES_AT_ONCE = 8, HELD_MAX = 1024, CHANGES = 128, PENDING = 32, LEARNED = 96, LOOKED = 64, PICKS = 64, WORKING = 48;
// WORN_MOST: a thing at each of the twenty places, a weapon, and nine for everybody else, as many as the player could fill before (nine of eighteen)
constexpr int WORN_MOST = 30, LAID_MOST = 16;
constexpr int LIMBS_CHANGED = 96;    // of CHANGES: so scripts always find room
constexpr float BLINDED = 4;         // points of perception that a broken head costs
constexpr float TICKS = 8192; // of the clock, in one second
constexpr float ORDER_HOLDS = 14.4f; // seconds that somebody stays with what a script had them do, once it is done (law 10.48)
constexpr float GROWS_IN = 3; // days that nobody comes near
struct Talk {
    Form who, topic;
    uint16_t line;
    uint8_t response, speaking, answers, said;
    uint16_t zero;
    float left;
    Answer answer[ANSWERS];
};
struct Box {
    Form message;
    uint16_t owner;   // the instance whose script asked; NO_INSTANCE: a result
    float values[2];
};
struct FadeNow { Form fade; uint16_t zero; float age; };
struct Pending { Form who, topic; uint16_t event, zero; }; // something to tell a script in the next frame
struct SaidToday { Form who; uint16_t line; float hour; };
struct Working { // a part of an aid that was taken, as long as it works
    Form item;      // or the habit, for what is missing
    uint16_t dose;  // its place in DOSES
    float amount;   // lent, or given in each second; below 0: taken
    uint32_t left;  // as `clock`; of a habit WANTING or HELD_BACK
};
constexpr uint32_t WANTING = 0xffffffff, HELD_BACK = 0xfffffffe; // a habit: something is missing now; something of the aid works, or a condition does not hold
struct WornNow { Form who, item; float left; }; // of all that somebody has of a kind, one: the part of its health that is left. The others are as new
struct LaidNow { // a pile that the player has put down
    Form item;
    uint16_t count;
    Form place;
    uint16_t left; // of the health of the used one among them; 0xffff: as new, 0: broken
    int16_t at[3];
    uint16_t when; // the player was last near it
};
static_assert(sizeof(LaidNow) == 16);
struct Pick { Form placed; uint16_t zero; float day; }; // a plant that waits to grow again, and when the player was last near it

struct State {
    uint32_t bytes, story; // of which file: its size and variables
    uint32_t clock;        // in TICKS, of play
    float clock_rest;
    uint32_t dice;
    uint16_t menu, menu_points;   // the second: how many skills to choose
    uint16_t attribute_points;    // the sum that a script asked for; with SKILL_MENU: attributes come first
    int16_t pressed;       // the button; -1: none
    uint16_t pressed_owner;
    Form place, active_quest;
    uint16_t boxes, speeches, fades, pendings, held, values, ranks, relations, learned, today, picks, workings;
    uint16_t waiting_menus[4];
    float time_speed;
    Form making;                  // with RECIPE_MENU: whose recipes are shown, a category
    Form trader;                  // with BARTER_MENU: who sells
    int16_t discount;             // of the seller, in percent
    uint16_t next_away;           // whom the outside looks after next, of those whom nobody sees; kept by it, as PersonNow::away is
    float round, round_now;       // seconds that this took for all of them the last time, and so far this time
    Player player;
    Talk talk;
    Speech speech[SPEECHES];
    Box box[BOXES];
    FadeNow fade[FADES_AT_ONCE];
    Pending pending[PENDING];
    SaidToday said_today[LOOKED];
    uint16_t learned_topics[LEARNED]; // newest first
    ValueNow value[CHANGES];
    RankNow rank[CHANGES];
    Relation relation[CHANGES];
    Pick pick[PICKS];
    Working working[WORKING]; // of the player, in the order in which it was taken
    Held item[HELD_MAX];
    uint16_t worn;
    int16_t hour_low;             // what is too little for the hour as a float, and below for the days: hours.cpp. 0 in saves from before there was this
    WornNow worn_now[WORN_MOST]; // the more is left, the sooner one is forgotten when there is no place
    uint16_t laid;
    int16_t days_low;
    LaidNow laid_now[LAID_MOST]; // the oldest first
    // behind it, sized by the file: variables, globals, quests, stages done, goals, lines said, placed, persons, perks, notes, last runs
};

enum class Shut : uint8_t { // what keeps the player from opening something, or from getting into a terminal
    OPEN, KEY, SKILL, PIN, // PIN: there is none to pick it with
    PICK                   // nothing but the work
};
enum class Deal : uint8_t {
    DONE,
    NOTHING, // it is none: nothing chosen, or something that is not there
    POOR,    // the player has not enough money
    FULL     // it has no room
};

// The sums of wear (wear.cpp): the part that a piece still protects; points of a weapon's health for one shot; of armour's for one hit.
float armour_good(float left);
void laid_at(const LaidNow &, float at[3]);
float shot_costs(const Wear &, const Wear *rounds);
float hit_costs(const float *settings, float through, float threshold);

class Story {
public:
    const Header *file = nullptr;
    State *state = nullptr;
    // Called for every step that a test may want to compare. Null in the game.
    void (*trace)(void *, const char *what, int a, int b, float c) = nullptr;
    void *trace_to = nullptr;
    // Called synchronously on a killing hit after health <= 0 and before kill() runs ON_DEATH (law 21.35).
    void (*before_death)(void *, Form who, Form by, Form weapon) = nullptr;
    void *before_death_to = nullptr;
    uint32_t faults = 0; // calls on nobody, full lists, scripts within scripts too deep
    bool aims = false;    // the disc has aimed fire: what a perk does to it counts
    uint8_t level = USUAL_LEVEL; // of difficulty: an option of the player's, kept by the outside
    float look_every = 0; // seconds between two looks for a new package; 0: only when a script asks

    static uint32_t needs(const Header *);       // bytes of State with its arrays
    void open(const Header *, void *memory);     // memory: `needs` bytes, aligned to 16
    void begin();                                // a new game
    const char *resume();                        // after `state` was read from a save; a message when it belongs to another file

    // --- the outside tells ---
    void tick(float seconds);                    // one frame
    // Before a tick: how many seconds of the recording asked for last are still to be heard. 0: none, or nothing was asked for.
    // It counts for that tick alone (39.1).
    void voice(float seconds);
    bool halted() const { return state->menu || state->talk.who || state->boxes; }
    void enter(Form place);                      // the player is there now and everything of it is loaded
    void is_at(Form placed, const float at[3], float yaw);
    void activate(Form placed, Form by);
    enum Touch { TOUCH_BEGINS, TOUCHES, TOUCH_ENDS };
    void touch(Form trigger, Form who, Touch);
    bool talk_to(Form person, Form topic = 0);   // false: has nothing to say
    void end_talk();                             // at once, whatever is being said
    void choose(int answer);
    void skip();                                 // the player does not want to hear the rest of this response
    int way_out() const;                         // while the answers are shown: the first one that ends the talk and does nothing else; -1: there is none (39.4)
    bool way_out_ahead() const { return way_ahead; } // while a line is said: whether the answers that would come after it let CIRCLE leave, as things stood when the line began
    void close_menu();
    void press(int button);
    float hurt(Form who, float amount, Form by, Form weapon = 0); // returns the health left
    void kill(Form who, Form by);
    bool hurt_limb(Form who, int value, float points); // one of LIMB_FIRST to LIMB_LAST; true: it broke now
    bool fight(Form who, Form with);             // false: does so already, or cannot
    void peace(Form who);
    void package_event(Form who, Form package, Event); // ON_PACKAGE_START, _DONE, _CHANGE
    // The player eats, wears or takes it off; nothing happens when `has_room` says no. `limb`: medicine for that one alone, LIMB_FIRST and on.
    void use(Form item, int limb = 0);
    bool has_room(Form item) const;              // for what an aid does over time
    void harm_ends();                            // whatever was still to take of the player's health
    // Recipes by their place in the table. Makes one: takes and gives what the recipe says, or does nothing (false).
    bool make(int recipe);
    bool makeable(int recipe) const;             // skill and things are there
    bool offered(int recipe);                    // it belongs on the list that is open
    void award(float experience);
    struct Gives { uint8_t value, how; uint16_t seconds; float amount; }; // `how`: DOSE_LENT or not; not lent: `amount` is all of it, however long it takes
    static constexpr int GIVES_MOST = 8;
    int gives(Form item, Gives *out, int most) const; // what taking it now would do, with the skill for it; how many
    float heals(Form item) const;                // health of it, that stays
    bool holds_dose(uint32_t dose) const;        // whether a dose's condition holds for the player now
    float mends(Form item, bool one) const;      // of a limb's condition, at once: of the one that it is used on, or of each
    float still_heals() const;                   // what is still to come from all that was taken
    float lent(int value) const;                 // to the player, by all that works now
    float habit_chance(Form item) const;         // that one more of it had made the player need it, 0 to 1, as it stands now
    bool has_habit(Form habit) const;
    void set_habit(Form habit, bool on);
    Change odds(int point, Form weapon, Form whom = 0) const; // what the player's perks do to a number of the rules, against somebody
    Form offers(int perk) const;                 // which rank of the entry `perk` of PERKS the player can choose at a new level; 0: none
    enum class Use : uint8_t { NONE, PART, ALL };
    Use use_of(Form perk) const;                 // how much of what it does has a meaning in our rules
    void lock(Form placed, bool on); // both sides of a door that has one lock
    Shut shut(Form placed) const;
    void picked(Form placed);        // for good, and there is something to learn from it
    void pin_broke();
    // With the seller whose menu is open. The first `mine` of the `n` things are the seller's, the others the player's; `count` of each change
    // sides (0: stays), and the money for all of it together. Everything or nothing.
    Deal trade(const uint16_t *item, const uint16_t *count, int n, int mine);

    // --- the outside asks ---
    bool next(Wanted &);                         // what is to be done, in order; false: nothing more
    float value(Form who, int value) const;
    float health_most(Form who) const;
    uint8_t broken(Form who) const;              // Limb: whose condition is at 0
    int count_of(Form who, Form item) const;
    Held *held_by(Form who, Form item);          // its entry among changed belongings; null: there is none
    // What somebody or something has as long as nothing of it has changed: f(item, how many), one item perhaps twice. Then, of the dead, what is found on them.
    template <class F> void each_had(Form who, F f) const {
        const Form base = base_of(who);
        if (is(base, Kind::PERSON)) pairs(t<Person>(PERSONS)[index(base)], f);
        if (is(base, Kind::THING)) pairs(t<Thing>(THINGS)[index(base)], f);
        if (placed_now(who).flags & DEAD) each_found(who, f);
    }
    template <class F> void each_found(Form who, F f) const {
        const Placed &p = t<Placed>(PLACED)[index(who)];
        if (p.type == PLACED_PERSON && p.key) pairs(t<Thing>(THINGS)[index(p.key)], f);
    }
    int give(Form who, Form item, int count, bool used = false); // negative: takes, or it is used up; returns what changed
    // Somebody came by it: `came` for each kind once all of it is there, then `hear`, and the scripts of these things are told, each once.
    void came(Form who, Form item);
    void hear();
    bool refuses(Form placed) const;             // a door, a machine or a thing that is destroyed: nobody can use it
    bool visible(Form placed) const;             // is there, not switched off or gone
    bool likes(Form who, Form other, Attitude) const;
    Form base_of(Form placed) const;
    const char *name_of(Form) const;
    const char *answer_text(int answer) const;
    bool answered(int answer) const; // it was given before
    int stage_of(Form quest) const { return is(quest, Kind::QUEST) ? quest_now(quest).stage : 0; }

    // --- of trading (trade.cpp) ---
    Form goods_of(Form seller) const;            // who or what has what it sells
    bool needed(Form item) const;                // by a task: it stays with who has it
    float weight_of(Form item) const;            // the one place that says so
    float carried(Form who) const;
    bool burdened(Form who) const;               // with too much to run
    bool for_sale(Form who, Form item) const;    // by the player, or by this seller
    float price(Form item, bool player_buys) const; // whole, or tenths below 1
    int money_of(Form seller) const;             // its own and what lies with the goods
    int balance(const uint16_t *item, const uint16_t *count, int n, int mine) const; // of such a trade; what the player gets, below 0: pays

    // --- of the fight (arms.cpp) ---
    int grown(Form who, Form *out, int most) const; // the weapons that shoot and are a part of its body
    bool disarm(Form who);                       // the weapon falls from its hand and is of no use to it any more; whoever takes it from its body can use it
    Form wields(Form who) const;                 // the weapon that it would take, or bare hands; 0: the file knows no hands
    bool has_on(Form who, Form item) const;     // it wears a thing of this kind now
    const Weapon *weapon(Form item) const;       // never null: something harmless for what is no weapon
    const Item *item(Form item) const;           // null: none
    const Throw *thrown(Form item) const;        // null: it does not leave the hand
    const Ammo *rounds(Form item) const;         // null: change nothing
    Form rounds_of(Form who, Form weapon) const; // which of those that fit it has with it; 0: none, or it takes none
    void protection(Form who, float &threshold, float &resistance) const; // of what it wears

    // --- of wear (wear.cpp) ---
    const Wear *wears(Form item) const;          // null: it stays as it is
    float condition(Form who, Form item) const;  // of the one that is in use, 0 to 1
    enum class Worn : uint8_t { SAME, LESS, BROKEN }; // LESS: from now on it does less than a new one
    Worn wear_out(Form who, Form item, float points);
    float shot_costs(Form weapon, Form rounds) const; // points of its health
    Worn armour_struck(Form who, float through, float threshold, int covers, Form *what = nullptr); // Covers; the worst of what befell it, and which
    void worn_goes(Form to, Form item, float left); // one that has been used came to somebody
    int lay(Form item, int n);                    // the player puts it down where they stand; returns how many
    bool take_laid(int which);
    bool laid_near(int which) const { return near(state->laid_now[which].place); }
    bool stands = false;                          // the player does, on firm ground: kept by the outside
    bool mendable(Form item) const;              // the player has another one for it
    bool mend(Form item);
    const Item *on_body(Form who) const;         // what it wears on the chest; null: nothing

    // --- used by the parts of the story among themselves and by tests ---
    void set_worn(Form who, Form item, float left); // 1: as new
    struct Run { // what a piece of code runs for
        Form self, other, topic; // other: who did it, or who listens
        uint16_t instance;       // whose variables are its own
        bool stopped;            // a call could not be done: the rest of this run is left out
    };
    float run(Code, Run &);
    bool holds(Code condition, Form self, Form other); // no condition holds
    float call(int function, Form on, const float *arguments, int count, Run &);
    int events(uint16_t instance, Event, Form filter, Form other, Form topic = 0); // runs the blocks for it; how many
    int events_of(Form placed, Event e, Form filter, Form other, Form topic = 0);
    bool set_stage(Form quest, int number);
    bool stage_done(Form quest, int number) const;
    void start_quest(Form);
    void stop_quest(Form);
    void set_goal(Form quest, int number, int flag, bool on);
    int goal(Form quest, int number) const;      // GoalState
    void show(Form placed, bool on);
    void say(Form who, Form to, Form topic, How);
    void open_menu(int menu, int points = 0);
    void show_message(Form message, uint16_t owner, const float *values, int count);
    Form choose_package(Form who, bool by_the_clock = false); // that: only from or to a plan with an hour, and none to talk
    void rest_hour(bool sleeps);                 // of a rest; `hour_seconds`: of play, that an hour stands for
    float hour_seconds() const;
    void set_value(Form who, int value, float to);
    void change_value(Form who, int value, float by);
    void change_damage(Form who, int value, float by);
    float natural(Form who, int value) const; // before anything changed it
    float lasting(int value) const;           // the player's, without wounds and without what is lent
    float uncut(int value) const;             // the player's now, not held to what is possible
    void aids_go_on(uint32_t ticks);
    void habits_go_on(Form only = 0);
    float held_amount(const Dose &, float amount) const;
    int rank_in(Form who, Form faction) const;   // -1: no member
    void set_rank(Form who, Form faction, int rank);
    int fame(Form reputation, int axis) const;
    bool in_region(Form region) const;           // the player, outdoors
    void set_perk(Form perk, bool on);           // of the player, with its effects. On again: its next rank
    int random(int below);
    void say_at_once(Form who, Form line);       // both its scripts run now, nothing is heard; for tests that name lines

    bool is(Form f, Kind k) const { return f && f < count(file, FORMS) && forms[f].kind == uint8_t(k); }
    uint16_t index(Form f) const { return forms[f].index; }
    // People of one kind who are not alike have an entry each, all with the number of their kind: for scripts they are the same.
    bool same(Form a, Form b) const { return a == b || (a && b && a < count(file, FORMS) && b < count(file, FORMS) && forms[a].id == forms[b].id); }
    const FormEntry *forms = nullptr;
    float *variables = nullptr, *globals = nullptr;
    QuestNow *quests = nullptr;
    PlacedNow *placed = nullptr;
    PersonNow *persons = nullptr;
    uint8_t *goals = nullptr, *lines = nullptr, *perks = nullptr, *notes = nullptr;
    uint32_t *stages = nullptr;    // one bit each
    uint32_t *last_run = nullptr;  // of an instance, by the clock
    float *passed = nullptr;       // seconds between its last two runs
    uint16_t *person_of = nullptr; // by placed: its place in persons, or NO_BODY
    int persons_count = 0;
    QuestNow &quest_now(Form f) const { return quests[forms[f].index]; }
    PlacedNow &placed_now(Form f) const { return placed[forms[f].index]; }
    PersonNow *person(Form placed) const;
    bool own(Form who); // gives somebody belongings that can change; false: there is no room for all of them, and nothing was done
    void want(Do, Form who = 0, Form what = 0, float number = 0, float seconds = 0, uint32_t clip = NO_CLIP, uint16_t line = 0);
    void tell(const char *what, int a = 0, int b = 0, float c = 0) const { if (trace) trace(trace_to, what, a, b, c); }

private:
    static constexpr int WANTED = 256;
    Wanted wanted[WANTED];
    uint32_t wanted_first = 0, wanted_end = 0;
    static constexpr uint32_t RUNS_MOST = 65536; // in one frame: scripts that call each other in circles must come to an end
    uint32_t runs = 0;
    int depth = 0;
    struct New { Form who, item; };
    static constexpr int NEWS = 128;
    New news[NEWS]; // to be told before the call ends that brought it, so no save needs it
    int news_first = 0, news_count = 0;
    void tell_new(New);

    template <class T> const T *t(Table table) const { return story::table<T>(file, table); }
    void later(Form who, Event, Form topic);
    void lay_out();
    uint32_t entries_that_hold(const Stage *entry, const Stage *end);
    void stage_completes(Form quest);
    void stage_fails(Form quest);
    bool script_has(uint16_t script, Event) const;
    bool run_in_frame(uint16_t instance, Event, Form filter, Form other);
    bool frame_quests(Event, Form filter, float seconds);
    void frame_others(Event, Form filter);
    void frame_blocks(bool menu, float seconds);
    void look_for_packages(float seconds);
    void look_at_plan(const PersonNow &);
    void time_goes(float hours);
    void fades_go_on(float seconds);
    void ordinary_use(Form placed, Form by);
    void start_run(uint16_t instance);
    bool near(Form place, Form from) const; // both loaded together
    bool near(Form place) const { return near(place, state->place); } // loaded: the place of the player, or the land around
    void speech_goes_on(float seconds);
    void talk_goes_on(float seconds);
    // What is still to be heard of a sentence's recording, as the console told it before this tick (39.1). Without a voice nothing is waited for.
    static constexpr float VOICE_LATE = 2; // seconds a sentence may wait for its recording after its own time, whatever the disc does (39.2)
    float voice_left = 0;           // seconds still to be heard; 0: none, or nothing is asked for
    float voice_waited = 0;         // seconds it has waited so far
    Form voice_who = 0;             // who asked for the voice that is counted; 0: nobody, or without a recording
    bool voice_with_player = false; // in a talk with the player, and not in passing
    void asked_voice(Form who, bool with_player, uint32_t clip) { // at every `SPEAK`: what the console tells from now on is of this sentence
        voice_left = voice_waited = 0;
        voice_who = clip == NO_CLIP ? Form(0) : who;
        voice_with_player = clip != NO_CLIP && with_player;
    }
    bool waits_for_voice(Form who, bool with_player, float seconds);
    void speak(Form who, Form topic, uint16_t line);
    void say_response();
    void line_over();
    void after_line();
    void answers_to_come(Talk &k); // the answers to the line of `k`, as they can be made now: for the talk, or for a copy of it (look_ahead)
    void offer(Talk &k, Form topic, bool answers);
    int way_out_of(const Talk &k) const; // the first answer of `k` that ends the talk and does nothing else; -1: there is none
    void look_ahead();                   // once a line begins: can CIRCLE leave the talk when it is over? (way_ahead)
    bool way_ahead = false;
    void cut(int speech);
    void end_speech(int speech);
    float response_seconds(Form who, uint16_t line, int response, uint32_t *clip) const;
    bool can_say(Form who, Form to, uint16_t line);
    int choose_line(Form who, Form to, Form topic, Form answers_to = 0, bool talking = false); // -1: none; talking: with somebody else than the player
    void begin_speech(Form who, Form to, Form topic, uint16_t line, How, const Speech *last = nullptr);
    void answer(const Speech &last);
    void mark_said(Form who, uint16_t line, bool always);
    bool ends(Form who, Form topic, uint16_t line);
    int follow_up(Form who, uint16_t line);
    void learn(const Line &);
    template <class Of, class F> void pairs(const Of &of, F f) const {
        const uint16_t *links = t<uint16_t>(LINKS) + of.first_item;
        for (int i = 0; i < of.items; ++i) f(Form(links[2 * i]), int(links[2 * i + 1]));
    }
    void full(Form who, Full what); // counts it and says so
    void count_stat(int stat, float by);
    double potency(Form item) const;
    void take(Form item, int limb);
    void give_dose(const Dose &, float amount, int one = 0);
    int move(Form from, Form to, Form item, int n);
    void refill();      // the sellers' chests
    void wait_to_grow(Form placed);
    void grow(Form from); // the player comes from there
    void laid_wait(Form from);
    void laid_away(int which);
    int laid_goes() const;
    bool waits_for(Form placed, Event) const;
    bool dim() const;
    friend struct Functions;
};

} // namespace story
