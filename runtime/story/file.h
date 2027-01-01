// The story file, version 18, as it lies in memory: quests, talk, people, belongings and their scripts. See
// format/story.md. Nothing here changes while playing; what does is in state.h.
#pragma once
#include <stddef.h>
#include <stdint.h>

namespace story {

using Form = uint16_t; // a place in the table of forms; 0: none
using Text = uint16_t; // a place in the table of texts; 0: empty
using Code = uint32_t; // a place in the code; 0: none, which as a condition means yes

enum class Kind : uint8_t {
    OTHER, QUEST, TOPIC, LINE, GLOBAL, ITEM, PERSON, THING, PLACED, PACKAGE, MESSAGE, PERK, FACTION, LIST, PLACE, NOTE, VOICE, RACE, SOUND, FADE,
    IDLE, WORLD, REGION, REPUTATION, HABIT, KINDS
};
// FormEntry::index of OTHER, FACTION, VOICE, IDLE, WORLD: nothing; of SOUND: its number in the sound file, or NO_BODY; of RACE: the text of
// its name; of NOTE: the text of what it says, its name in the first line, or 0; of REPUTATION: the most that good or bad fame comes to;
// of REGION: where in LINKS it begins: its WORLD, how many rings, and of each ring how many corners and their x and y, floats in two halves,
// the lower first.

struct FormEntry {
    uint32_t id;    // its number where it was made; 0xff...: only the game's own copy is taken from it
    uint8_t kind;   // Kind
    uint8_t flags;  // FormFlag
    uint16_t index; // in the table of its kind
};
enum FormFlag : uint8_t {
    VOICE_NAMED_ONLY = 1, // of a VOICE: says only lines that are LINE_NAMED or have it as speaker
    RACE_OFFERED = 1      // of a RACE: the player may be one
};

enum ScriptKind : uint8_t { SCRIPT_THING, SCRIPT_QUEST, SCRIPT_EFFECT };
enum Event : uint16_t {
    GAME_MODE, MENU_MODE, ON_ACTIVATE, ON_LOAD, ON_ADD, ON_EQUIP, ON_UNEQUIP, ON_DROP, ON_DEATH, ON_HIT, ON_HIT_WITH, ON_MURDER, ON_COMBAT_END,
    ON_START_COMBAT, ON_TRIGGER, ON_TRIGGER_ENTER, ON_TRIGGER_LEAVE, ON_PACKAGE_START, ON_PACKAGE_DONE, ON_PACKAGE_CHANGE, ON_PACKAGE_END,
    SAY_TO_DONE, ON_RESET, ON_OPEN, ON_CLOSE, ON_SELL, ON_GRAB, ON_RELEASE, ON_DESTRUCTION, ON_FIRE, ON_ALARM,
    EFFECT_START, EFFECT_UPDATE, EFFECT_FINISH, EVENTS
};
struct Script {
    uint16_t variables, first_block, blocks;
    uint8_t kind, zero;
};
struct Block {
    uint16_t event;
    uint16_t filter; // a form, or for MENU_MODE the number of a menu; 0: any
    Code code;
};
struct Instance { // the variables of one quest or placed thing that has a script
    uint16_t script;
    Form owner;
    uint32_t first_variable;
};

enum QuestFlag : uint8_t { QUEST_STARTS = 1, QUEST_REPEATS = 2 }; // runs from the beginning; a stage may be set again
struct Quest {
    Form form;
    Text name;
    uint16_t instance; // NO_INSTANCE: without a script
    uint8_t priority, flags;
    uint16_t first_stage, stages, first_goal, goals;
    float delay; // seconds between two runs of its script
    Code condition;
};
constexpr uint16_t NO_INSTANCE = 0xffff;
enum StageFlag : uint16_t { STAGE_COMPLETES = 1, STAGE_FAILS = 2, STAGE_CONTINUES = 4 }; // the last: another entry of the stage before
struct Stage {
    uint16_t number, flags;
    Code condition, result;
    Text log;
    uint16_t quest;
};
struct Goal {
    uint16_t number;
    Text text;
    uint16_t first_target, targets;
};
struct Target {
    Form placed;
    uint16_t zero;
    Code condition;
};

enum TopicType : uint8_t { TOPIC, CONVERSATION, COMBAT, PERSUASION, DETECTION, SERVICE, MISCELLANEOUS, RADIO };
constexpr uint8_t TOPIC_TOP = 128; // in Topic::type: offered without having been learned
struct Topic {
    Form form;
    Text name;
    float priority;
    uint16_t first_line, lines; // in ORDER; the most important quest's first
    uint8_t type, linked;       // linked: topics with lines that answer this one, at first_linked in the links
    uint16_t first_linked;
};
enum LineFlag : uint16_t {
    LINE_GOODBYE = 1, LINE_RANDOM = 2, LINE_ONCE = 4, LINE_RUNS_AT_ONCE = 8, LINE_REFUSAL = 16, LINE_RANDOM_END = 32, LINE_ONCE_A_DAY = 256, LINE_DARK = 512,
    LINE_NAMED = 1024,    // its condition, or its quest's, says who may say it
    LINE_CONTINUES = 2048, // goes on where another line of the topic ended: offered only when no other can be
    LINE_DIM = 4096, LINE_BRIGHT = 8192, // only to a player of little, or not so little, intelligence
    LINE_ACTS = 16384     // its results do something
};
struct Line {
    Form form, topic, quest;
    Form speaker;       // a person; 0: whoever its condition allows
    uint16_t flags;
    Text prompt;        // what the player says; empty: the name of the topic
    uint16_t first_response, first_link; // links: topics offered next, topics learned, lines that may follow, topics whose lines answer
    uint8_t responses, choices, learned, follows, answers; // the last: this line only answers those topics (Link From)
    uint8_t type;       // TopicType
    uint8_t challenge;  // a skill (its actor value + 1) named before the prompt; 0: none
    uint8_t needed;     // and how much of it
    Code condition, begin, end;
};
struct Response {
    Text text;
    uint8_t emotion, strength;
    uint16_t first_voice, voices;
};
struct Voiced { // a response as one voice says it
    Form voice;     // 0: any
    uint16_t zero;
    uint32_t clip;  // in SPEECH.DAT; NO_CLIP: only the text
    float seconds;
};
constexpr uint32_t NO_CLIP = 0xffffffff;

enum PersonFlag : uint8_t { PERSON_FEMALE = 1, PERSON_ESSENTIAL = 2, PERSON_CREATURE = 4,
    PERSON_LOUD = 8, PERSON_SILENT = 16, // a creature's steps, louder or quieter than a person's
    PERSON_KIND = 32 }; // times what kind of creature, 0 to 7, as GetIsCreatureType counts them
constexpr int SPECIALS = 7, SKILLS = 14;
struct Person {
    Form form;
    Text name;
    Form race, voice;
    uint8_t flags, level;
    uint8_t special[SPECIALS], skills[SKILLS];
    uint8_t aggression, confidence, assistance;
    uint16_t health, damage, reach;
    uint16_t first_package, packages, first_faction, factions; // all in the links
    uint16_t first_item, items; // pairs in the links: item, count
    uint16_t body;       // the number of its actor file; NO_BODY: not drawn
    uint16_t experience; // for whoever kills it
    uint16_t alarm;      // attacks a stranger who comes nearer than this; 0: does not mind
    uint16_t pause, strikes; // its own attack: hundredths of a second from one to the next, and until it hits. 0: not known
    uint16_t deals_in;   // SoldAs
};
constexpr uint16_t NO_BODY = 0xffff;

enum SoldAs : uint16_t { // what sellers deal in, one bit each
    SOLD_WEAPONS = 1, SOLD_CLOTHES = 2, SOLD_DRINKS = 4, SOLD_BOOKS = 8, SOLD_FOOD = 16, SOLD_DRUGS = 32, SOLD_MEDICINE = 64, SOLD_OTHER = 128,
    NEEDED = 0x8000 // no kind: a task needs it. It is not sold, put down or put anywhere, and weighs nothing
};
enum ItemType : uint8_t { ITEM_MISC, ITEM_WEAPON, ITEM_WORN, ITEM_AID, ITEM_AMMO, ITEM_KEY, ITEM_BOOK };
// The places on the body that what is worn covers, one bit each in Item::slots: nothing above the twenty is there.
enum BodyPlace : uint32_t {
    PLACE_HEAD = 1u << 0, PLACE_HAIR = 1u << 1, PLACE_UPPER_BODY = 1u << 2, PLACE_LEFT_HAND = 1u << 3, PLACE_RIGHT_HAND = 1u << 4,
    PLACE_WEAPON = 1u << 5, PLACE_ARM = 1u << 6, PLACE_BACK = 1u << 7, PLACE_NECKLACE = 1u << 8, PLACE_HEADBAND = 1u << 9,
    PLACE_HAT = 1u << 10, PLACE_GLASSES = 1u << 11, PLACE_NOSE_RING = 1u << 12, PLACE_EARRINGS = 1u << 13, PLACE_MASK = 1u << 14,
    PLACE_CHOKER = 1u << 15, PLACE_MOUTH = 1u << 16, PLACE_ADDED = 7u << 17, // the last: three additions to the body
    EVERY_PLACE = 0xfffffu
};
// What comes off with a head: all that is worn on it, unless it covers the upper body too, as a suit with a hood
constexpr uint32_t ON_THE_HEAD = PLACE_HEAD | PLACE_HAIR | PLACE_HEADBAND | PLACE_HAT | PLACE_GLASSES | PLACE_NOSE_RING | PLACE_EARRINGS | PLACE_MASK | PLACE_MOUTH;
constexpr bool off_with_the_head(uint32_t places) { return (places & ON_THE_HEAD) != 0 && (places & PLACE_UPPER_BODY) == 0; }
struct Item {
    Form form;
    Text name;
    uint32_t value;
    float weight;
    uint8_t type;       // ItemType
    uint8_t zero;
    uint16_t instance;   // of its script, when it can have only one
    uint16_t damage, rounds;
    float seconds;       // between two shots; how long an aid works; what something worn takes off every hit, in percent
    Form ammo;
    uint16_t skill;      // an actor value
    uint16_t armour;     // tenths
    uint16_t first_dose; // what an aid does
    uint16_t sold_as;    // 0, or NEEDED: nobody buys or sells it
    uint8_t doses, aid;  // the second: AidKind
    uint16_t body;       // ItemBody
    uint8_t habit;       // whoever takes it may come to need it: a row of HABITS, plus 1
    uint8_t chance;      // of that, in percent; with a dose that counts (DOSE_COUNTS), by the count instead
    uint32_t slots;      // for ITEM_WORN: BodyPlace, every place on the body that it covers
};
enum AidKind : uint8_t { AID_FOOD = 1, AID_MEDICINE = 2 }; // whose skill makes it heal more
enum ItemBody : uint16_t { BODY_NONE, BODY_LIGHT, BODY_MEDIUM, BODY_HEAVY }; // what is worn on the chest, and how much it hinders who sneaks

enum ThingFlag : uint8_t { THING_TERMINAL = 1, THING_SPEAKER = 2, THING_REFILLS = 4 }; // the last: twice a week, if it is a seller's chest
struct Thing { // anything else that has a name
    Form form;
    Text name;
    uint16_t first_item, items; // pairs in the links, when it is a container
    uint8_t type, flags;        // PlacedType; ThingFlag
    uint16_t zero;
};
struct Place { // a room, or a square of the land
    Form form;
    Text name;
    Form world; // 0: indoors
    int8_t x, y;
    uint16_t room, zero; // the number of its room file on the disc; NO_ROOM: it is not there
};
constexpr uint16_t NO_ROOM = 0xffff;

enum PlacedFlag : uint16_t { PLACED_OFF = 1, PLACED_PARENT_INVERTS = 2, PLACED_DEAD = 4, PLACED_LOCKED = 8, PLACED_SPHERE = 16, PLACED_SOLID = 32,
    PLACED_LOOSE = 64,    // seen as a part of the room's picture, which can be taken out of it (core/loose.h)
    PLACED_SILENT = 128,  // somebody without a line to begin a talk with, as most animals
    PLACED_ONE_LOCK = 256 }; // a door that has one lock with its other side, which is its `link`
enum PlacedType : uint8_t { PLACED_OTHER, PLACED_PERSON, PLACED_MARKER, PLACED_TRIGGER, PLACED_DOOR, PLACED_ITEM, PLACED_CONTAINER, PLACED_ACTIVATOR, PLACED_FURNITURE };
struct Placed {
    Form form, base, place;
    uint16_t instance;
    uint16_t flags;
    uint8_t type, count; // PlacedType; furniture: 1 one sits on it, 2 lies, 0 neither
    Form parent, link; // switched on and off with it; the one it is linked to (see PLACED_ONE_LOCK)
    float at[3], turn[3];
    float half[3];     // of a trigger; a door: where one arrives; furniture: where one's origin is while one uses it
    float yaw;         // a door, furniture: and looks
    Form other;        // a door: the place behind it; a person: the chest with the goods that this one sells; a terminal: its page, a message
    uint16_t model;    // a part of the models in its room's cast; NO_BODY: not drawn by itself
    float middle[3], size; // of what is seen of it there, and how far that reaches from its middle; size 0: nothing is seen
    Form key;          // opens it for good; of a person: a THING that holds what is found on them besides once they are dead; of a bed: whose it is, a PERSON or a FACTION
    uint8_t lock;      // how hard it is, as lock.h says; of a terminal: to be let in
    uint8_t shape;     // of the box of what is seen of it, together with `size`: play/look.cpp; 0: nobody knows
};

enum PackageType : uint8_t {
    PACKAGE_FIND, PACKAGE_FOLLOW, PACKAGE_ESCORT, PACKAGE_EAT, PACKAGE_SLEEP, PACKAGE_WANDER, PACKAGE_TRAVEL, PACKAGE_ACCOMPANY, PACKAGE_USE,
    PACKAGE_AMBUSH, PACKAGE_FLEE, PACKAGE_SANDBOX = 12, PACKAGE_PATROL, PACKAGE_GUARD, PACKAGE_TALK, PACKAGE_SHOOT, PACKAGE_TYPES
};
enum PackageWhere : uint8_t { WHERE_NEAR_PLACED, WHERE_IN_PLACE, WHERE_CURRENT, WHERE_HOME, WHERE_THING, WHERE_NONE = 255 };
struct Package {
    Form form, topic;
    uint8_t type, where; // PackageType; Where
    Form at;            // a placed thing or a place
    float radius;
    Form target;        // placed, or a base
    uint8_t hour, hours; // from when, for how long; hour 255: always
    uint32_t flags;
    Code condition, begin, end, change;
};

// How the player's eyes move while a script has them do this package. Those of one package follow each other; the last one's end stays.
struct Sight {
    Form package;
    uint16_t points, rate; // a second
    uint16_t again;        // 1: begins again when it ends, for as long as the player has the package. Others are seen to their end.
    uint32_t first;
};
struct SightPoint { // from the feet, x to the right, y ahead; 1/16 unit; the turn as x y z w times 32,767
    int16_t at[3], zero, turn[4];
};

struct Message {
    Form form;
    Text title, text;
    uint16_t first_button;
    uint8_t buttons, box;
    uint16_t seconds;
};
struct Button {
    Text text;
    Form then;      // the message that follows when it is pressed
    Code condition;
    Code does;      // of a terminal: runs then, for the terminal itself
};
enum PerkFlag : uint8_t { PERK_TRAIT = 1, PERK_SHOWN = 2, PERK_OFFERED = 4 }; // the last: at a new level
struct Perk {
    Form form;
    Text name, text;
    uint8_t flags, level;
    uint16_t first_effect, effects;
    uint16_t asked; // how many conditions and scripts ask whether one has it
    Form next;      // its next rank, which takes the place of this one
    Code condition;
    Form quest;     // is brought to this stage when one gets the perk
    uint16_t stage;
};
struct Effect { // of a perk while one has it
    uint16_t value;
    int16_t amount;
};
struct Fade { // of the whole picture, over some seconds or until taken off
    Form form;
    uint16_t first_key;
    uint8_t keys, lasts; // lasts: as its first key says, until taken off
    uint16_t zero;
    float seconds;
};
struct FadeKey {
    float at;            // 0 to 1 of its time
    uint8_t colour[4];   // the last: how much of it covers the picture
};
struct ListEntry {
    uint16_t first, count; // in the links
};
struct ValueEntry { // an actor value with a name: an attribute or a skill
    uint16_t value;
    Text name, short_name, text;
};
enum Attitude : uint8_t { NEUTRAL, ENEMY, ALLY, FRIEND };
struct Relation { // what one faction thinks of another
    Form a, b;
    uint16_t attitude, zero;
};
enum Setting { // numbers of the rules, from the file (table SETTINGS)
    SKILL_BASE, SKILL_PER_POINT, SKILL_PER_LUCK, TAG_BONUS, HEALTH_BASE, HEALTH_PER_ENDURANCE, HEALTH_PER_LEVEL, CARRY_BASE, CARRY_PER_STRENGTH,
    ACTION_BASE, ACTION_PER_AGILITY, LEVEL_FIRST, LEVEL_STEP, SAY_ONCE_HOURS, DIM_INTELLIGENCE, SPECIAL_POINTS, TAGS, TRAITS,
    DAMAGE_TIMES, DAMAGE_BASE, DAMAGE_PER_SKILL, BLOW_PER_STRENGTH, BLOW_STRENGTH, HANDS_BASE, HANDS_PER_SKILL, SNEAK_SHOT, SNEAK_BLOW, CRITICAL_BASE,
    CRITICAL_PER_LUCK, RESISTANCE_MOST, REACH, SPREAD_UNAIMED, SPREAD_WALKING, SPREAD_RUNNING, SPREAD_STANDING, SPREAD_SKILL, SPREAD_LEAST, SPREAD_STRENGTH,
    SPREAD_ASKED, KILL_SHARE,
    BUY_BASE, BUY_PER_SKILL, SELL_BASE, SELL_PER_SKILL, // of trading; for a skill of 100
    PICKED, PICKED_LAST = PICKED + 4, // experience for a lock, very easy to very hard
    MEDICINE_BASE, MEDICINE_TIMES, FOOD_BASE, FOOD_TIMES, // how much more heals; the second and fourth for a skill of 100
    NOTICE_BASE, NOTICE_SKILL, NOTICE_REACH, NOTICE_OUTDOORS, NOTICE_FALLS, NOTICE_NO_LINE, // of being noticed (play/notice.h)
    NOTICE_STEPS, NOTICE_PER_WEIGHT, NOTICE_RUNNING, NOTICE_ACTION, NOTICE_SOUND, NOTICE_SEEN_MOVING, NOTICE_SEEN_RUNNING, NOTICE_LIGHT_PLUS, NOTICE_LIGHT,
    NOTICE_UNSEEN, NOTICE_IN_DARK, NOTICE_SENSES_LEAST, NOTICE_SENSES_MOST, NOTICE_ALERT, NOTICE_ASLEEP, NOTICE_BUSY, NOTICE_PER_LEVEL, NOTICE_BEGINNER,
    NOTICE_BEGINNER_LESS, NOTICE_MEDIUM, NOTICE_HEAVY,
    NOTICE_NOTICED, NOTICE_SEEN,     // above these somebody is noticed, and seen
    NOTICE_ASIDE,                    // so far from straight ahead one still sees, in degrees
    NOTICE_LOUD, NOTICE_NORMAL, NOTICE_SILENT, // what a weapon of this loudness counts
    SNEAK_SPEED,                     // of who sneaks, a part of the usual one
    GUARD_STOPS,                      // the part of a blow that a raised guard stops
    BLAST_EDGE,                      // the part of a blast's damage that is left at its edge
    THROW_FALLS,                     // units a second, each second, for a Throw::falls of 1
    THROW_LEAST, THROW_WIND_UP,      // the part of its speed without drawing back, and the seconds until it is all of it
    THROW_BOUNCES, THROW_INTO, THROW_ALONG, THROW_SLOWS, // what is left of the speed after a bounce; of what rolls: into the ground, along it, and lost in a second
    MINE_LEAST, MINE_OUTDOORS, MINE_FUSE, // seconds; how much farther it feels outdoors; the part of its fuse without any skill
    FRIEND_HIT_LASTS, FRIEND_HIT_APART, // seconds that a hit by a friend is remembered, and until the next one counts
    FRIEND_HITS, FRIEND_HITS_CALM, ALLY_HITS, ALLY_HITS_CALM, // so many are let pass, in a fight and out of one; 1000: any number
    HABIT_FROM, // what a dose that counts must come to; each more is one in a hundred
    FALL_FROM, FALL_POWER, FALL_TIMES, // of falls: so deep they begin to hurt, then what is deeper to this power and times this
    ARMOUR_WEARS, // the part of a hit, up to what the armour stops, that what is worn loses of its health
    SACK, // the part of every room's models that stands for what the player puts down and has no model there; 65535: none
    SETTINGS_COUNT
};
enum Known { // forms that the rules themselves must know (table KNOWN)
    PLAYER, PLAYER_PERSON, GREETING, FAREWELL, HOUR, DAYS, TIME_SCALE, MONEY, HIT_LINE, DEATH_LINE, FIGHT_LINE, START_QUEST, START_PLACE,
    FISTS, // the weapon of who has none
    PIN,   // what a lock is picked with
    KNOWNS
};

// How a weapon is held and used, numbered as GetWeaponAnimType does.
enum WeaponKind : uint8_t {
    WEAPON_OTHER, WEAPON_HANDS, WEAPON_BLOW, WEAPON_LONG_BLOW, WEAPON_PISTOL, WEAPON_RIFLE, WEAPON_REPEATER, WEAPON_HEAVY, WEAPON_LAUNCHER, WEAPON_THROWN,
    WEAPON_MINE, WEAPON_DROPPED, WEAPON_KINDS
};
enum WeaponFlag : uint8_t {
    WEAPON_AUTOMATIC = 1, WEAPON_IGNORES_ARMOUR = 2,
    WEAPON_GROWN = 4,  // part of a creature's body
    WEAPON_PLAYERS = 8, // nobody else chooses it
    WEAPON_ON_HIT_SHIFT = 4,
    WEAPON_ON_HIT_MASK = 0x30 // bits 4..=5: OnHit code (0 normal, 1 dismember, 2 explode, 3 neither)
};
struct Weapon { // what an item of the type ITEM_WEAPON does besides; in the order of `item`
    Form item;
    uint8_t kind, flags;
    uint8_t pellets, uses;   // of one shot: how many fly, how many rounds it takes
    uint8_t strength, skill; // asked for
    uint16_t range;
    uint16_t reach;          // of a blow, in hundredths of the usual one
    uint16_t critical;       // damage besides
    uint16_t resist;         // the actor value that protects from it; 0: only armour
    float chance;            // of a critical hit, times the luck
    float spread, reload;    // the least; seconds
    uint16_t part;           // of the models in every cast file; NO_BODY: nothing to see
    uint16_t sound;          // WeaponSound
    uint16_t least, most;    // how far away whoever has it as a part of the body uses it, units; `most` 0: as far as one likes
};
enum WeaponSound : uint16_t { SOUND_NONE, SOUND_LOUD, SOUND_NORMAL, SOUND_SILENT };
struct Change { float times, plus; };
struct Ammo { // what rounds change; in the order of `item`; those that change nothing are not here
    Form item;
    uint8_t pellets, zero;   // 0: as the weapon says
    Change damage, threshold, resistance, spread;
};

enum Covers : uint8_t { COVERS_HEAD = 1, COVERS_BODY = 2 };
struct Wear { // how a thing is worn out; in the order of `item`; what is not here stays as it is
    Form item;
    uint16_t health; // of a new one, in points; 0: these are rounds
    uint16_t covers; // Covers: hits on this part wear it
    uint16_t zero;
    Change costs;    // of a weapon: `plus` points for each shot, and each blow that lands; of rounds: what they change of that
};

struct Recipe { // what one can make of something; in the order in which they are shown
    Form form;
    Text name;
    Form category, subcategory; // it is on the list of either
    uint16_t first;             // pairs in the links, item and count: first what it takes, then what it gives
    uint8_t takes, gives;
    uint16_t skill, level;      // an actor value and how much of it; 0: none is asked for
    Code condition;             // of the player; without it the recipe is not on the list
};

enum DoseHow : uint8_t {
    DOSE_LENT = 1,  // for so many seconds, and then it is given back; without it: so much in each second, or once
    DOSE_TAKES = 2, // instead of giving
    DOSE_FIXED = 4, // whatever the skill
    DOSE_LIMBS = 8, // the limbs too: each a sixth of it, or all of it when `value` is a limb
    DOSE_COUNTS = 16 // changes nothing: `amount` for each time that it was taken within these seconds
};
struct Dose { // a part of what an aid does, when the condition holds for who takes it
    uint16_t amount, seconds; // 0 seconds: once
    uint8_t value, how;       // an actor value; DoseHow
    uint16_t zero;
    Code condition;
};
// Where in the rules a perk changes a number; the numbers are the game's.
enum Point : uint8_t {
    POINT_DAMAGE = 0, POINT_CRITICAL = 2, POINT_LIMB = 6, POINT_AIMED = 8, POINT_EXPERIENCE = 9, POINT_POINTS = 10, POINT_SPREAD = 34, POINT_RELOAD = 37, POINT_DRAW = 38, POINT_AIMED_COST = 40, POINT_RATE = 43,
    POINT_SEE_HEALTH = 47, POINT_LIGHT_ITEM = 55, POINT_THRESHOLD = 56, POINT_THRESHOLD_ATK = 58, POINT_THROW = 59, POINT_ITEM_DMG = 68,
    POINT_UNKNOWN = 255 // it asks for something that we cannot, and changes nothing
};
enum Doing : uint8_t { SETS = 1, ADDS, TIMES };
struct Habit { // what is missing to who needs an aid, as long as nothing of it works in them
    Form form;
    uint16_t first_dose; // each lent, until somebody cures it
    Text name;
    uint8_t doses, zero;
};
struct Odd { // what a perk does there while one has it
    Form perk;
    uint8_t point, doing;
    uint16_t skills; // only with weapons of these: a bit for each from BARTER on; 0: with all
    Form list;       // only with weapons of this list
    float number;
    Code mine, whom; // asked of the player, and of whom it is against
};

// How somebody fights besides; one for each entry of PERSONS.
struct Manner {
    uint8_t guards_struck, guards; // percent: that they guard themselves when a blow is on its way, and when none is
    uint16_t least, most;          // hundredths of a second that they do so
    uint8_t throws, cover;         // 1: also throws what bursts; percent: that they look for something to stand behind when they shoot
    uint8_t hides[2], fires[2];    // tenths of a second, least and most: behind it, and out of it
};
enum ThrowWay : uint8_t {
    THROW_HITS,    // like a shot, only slower
    THROW_BURSTS,  // at whatever it meets
    THROW_ROLLS, THROW_JUMPS, // over the ground or off it, until its fuse is over
    THROW_WAITS,   // lies until somebody comes near
    THROW_WAYS
};
enum ThrowFlag : uint8_t {
    THROW_KEPT = 1, // can be taken up again where it comes to rest
    THROW_WOUND = 2 // goes farther when one draws back for longer
};
struct Throw { // how a weapon flies that leaves the hand, and how it bursts; in the order of `item`
    Form item;
    uint8_t way, flags;
    uint16_t speed, near;  // units a second; how near one may come to what waits
    float falls, fuse, jumps; // times THROW_FALLS; seconds; times THROW_BOUNCES
    uint16_t damage, radius, force, sound; // of the blast; the last: WeaponSound
};

enum Table {
    TEXTS, LETTERS, NUMBERS, CODE, FORMS, LINKS, GLOBALS, SCRIPTS, BLOCKS, INSTANCES, QUESTS, STAGES, GOALS, TARGETS, TOPICS, LINES, RESPONSES,
    VOICED, PERSONS, ITEMS, THINGS, PLACES, PLACED, PACKAGES, MESSAGES, BUTTONS, PERKS, EFFECTS, FADES, FADE_KEYS, LISTS, VALUES, RELATIONS, SETTINGS, KNOWN,
    ORDER, SIGHTS, SIGHT_POINTS, WEAPONS, AMMO, RECIPES,
    LOOSE, // places in PLACED of what has the flag PLACED_LOOSE, u16, in the order of their numbers
    DOSES, ODDS, MANNERS, THROWS, HABITS,
    WEARS, // of weapons, of what is worn, and of rounds
    TABLES
};
struct Header {
    char magic[4]; // STRY
    uint32_t version, bytes, variables;
    struct { uint32_t offset, count; } table[TABLES];
};
static_assert(sizeof(FormEntry) == 8 && sizeof(Script) == 8 && sizeof(Block) == 8 && sizeof(Instance) == 8 && sizeof(Quest) == 24);
static_assert(sizeof(Stage) == 16 && sizeof(Goal) == 8 && sizeof(Target) == 8 && sizeof(Topic) == 16 && sizeof(Line) == 36);
static_assert(sizeof(Response) == 8 && sizeof(Voiced) == 12 && sizeof(Person) == 64 && sizeof(Item) == 44 && sizeof(Placed) == 80);
static_assert(sizeof(Package) == 36 && sizeof(Message) == 12 && sizeof(Button) == 12 && sizeof(Perk) == 24 && sizeof(ValueEntry) == 8);
static_assert(sizeof(Thing) == 12 && sizeof(Place) == 12 && sizeof(Effect) == 4 && sizeof(Fade) == 12 && sizeof(FadeKey) == 8 && sizeof(Relation) == 8);
static_assert(sizeof(Sight) == 12 && sizeof(SightPoint) == 16 && sizeof(Weapon) == 36 && sizeof(Ammo) == 36 && sizeof(Recipe) == 20 && sizeof(Manner) == 12 && sizeof(Throw) == 28 && sizeof(Dose) == 12 && sizeof(Habit) == 8 && sizeof(Wear) == 16);

// The language of scripts and conditions: words of 32 bits, the operation in the low 8, a signed operand in the upper 24.
// Toward zero, held to 32 bits; 0 for what is no number, which the console does not know.
inline int32_t to_whole(float v) { return v >= 2147483520.0f ? 2147483520 : v > -2147483648.0f ? int32_t(v) : v == v ? INT32_MIN : 0; }

// Every value is a number; a form is its place in the table.
enum Op : uint8_t {
    OP_END, OP_NUMBER, OP_INT, OP_SELF, OP_TARGET,       // push: from the table of numbers; the operand; who it runs on; with whom
    OP_GET, OP_GET_OWN, OP_GET_OF, OP_GET_GLOBAL,        // a variable: of the whole story; its own; of the form on the stack
    OP_SET, OP_SET_OWN, OP_SET_OF, OP_SET_GLOBAL,        // for OP_SET_OF the form lies below the value
    OP_WHOLE,                                            // cuts off what is behind the point
    OP_ADD, OP_SUB, OP_MUL, OP_DIV, OP_MOD, OP_NEG, OP_NOT, OP_EQ, OP_NE, OP_LT, OP_LE, OP_GT, OP_GE, OP_AND, OP_OR,
    OP_JUMP, OP_JUMP_IF_NOT,                             // to a place in the code
    OP_CALL,                                             // function | arguments << 16 | on << 23; on: whom it runs on lies below them
    OP_POP, OPS
};
constexpr int STACK = 16; // no script needs more; story_check makes sure

template <class T> const T *table(const Header *h, Table t) {
    return reinterpret_cast<const T *>(reinterpret_cast<const uint8_t *>(h) + h->table[t].offset);
}
inline uint32_t count(const Header *h, Table t) { return h->table[t].count; }
inline Form to_form(const Header *h, float v) { return v >= 1 && v < float(count(h, FORMS)) ? Form(v) : Form(0); } // of a script
inline const char *text(const Header *h, Text t) { return reinterpret_cast<const char *>(table<uint8_t>(h, LETTERS)) + table<uint32_t>(h, TEXTS)[t]; }

// A message when a file of `size` bytes is damaged, otherwise null. What passes cannot make anything here read or write
// outside: every number is in range, every jump lands in the same script's code, no stack is too deep or empty.
const char *check(const Header *h, uint32_t size);

} // namespace story
