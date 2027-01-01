// The fight while a story is played: the player's weapon (weapon.cpp), what a shot or a blow meets and does (strike.cpp), and
// whom everybody else fights and how (minds.cpp). What a hit costs is worked out by fight.h; who is whose enemy stands in the story.
#pragma once
#include "aimed.h"
#include "chain.h"
#include "fight.h"
#include "input.h"
#include "story.h"

struct Glow;
namespace play {

struct Game;
struct Walker;

// The player's weapon.
struct Arms {
    story::Form item;      // in the hand, or on the way there
    story::Form rounds;    // what it is loaded with; 0: nothing
    int loaded;            // of those among the belongings, how many are in the weapon; story::Held::loaded keeps it for each
    bool out, turned;      // out: to be in the hand; turned: SQUARE is still held after it did so
    float raise, aim;      // 0 to 1: away to ready, hip to eye
    float wait, reload;    // seconds until the next shot, and until it is loaded; 0: not loading
    float lands;           // seconds until the blow lands; 0: none is on its way
    float held, wanted;    // seconds that SQUARE is held; for which a pressed R1 still counts
    float kick, hurt;      // 1 to 0 after a shot, and after a hit
    float hurt_dir[2];     // unit (x, y) in world space toward the blow's source (24.1)
    bool hurt_has_dir;
    float swing;           // of a blow, 0 to 1; 0: none
    float winds;           // seconds that a throw is drawn back for; 0: none is
    float reels, sway;     // seconds until a broken body reels again from a hit; into the figure that a broken arm makes (limbs.h)
    float guard;           // 0 to 1: how far the weapon is held up against blows; it stops them at 1
};

constexpr int FRIEND_HITS_MOST = 20; // no more are counted: at the usual distance they do not fit into the time

// How somebody else fights; one beside each place in People::list.
struct Foe {
    story::Form who, enemy; // who has this place; whom it fought in the last step
    story::Form weapon;
    bool wary_me;           // wary because of the player, not somebody else (24.10); sits in padding after `weapon`
    float changed;          // seconds since it took another of its body's weapons
    enum Doing : uint8_t { CALM, STRIKES, SHOOTS, SEARCHES, FLEES, WARY, THROWS } doing;
    bool sees;
    uint8_t burst, loaded;  // shots left in this burst, and in the weapon
    float wary;             // seconds that it still looks for who it only suspects, at `last`; without an enemy
    float unseen;           // seconds since it saw its enemy
    float turned;           // seconds since it turned to its enemy
    float wait, lands, reload;
    float steady;           // seconds that it aims
    float hurt;             // 1 to 0 after a hit
    float flinch;           // seconds that it still stands for being hit; below 0: until it may again
    float strike;           // seconds since its last blow or shot began
    float last[3];          // where its enemy was seen last
    float harmed;           // by the player
    float rests;            // seconds that somebody who cannot die has been down
    float guard, reacts;    // seconds that it still holds its guard up; until it does so because a blow is coming; 0: neither
    bool saw;               // that blow
    uint8_t hits[2];        // by a friend, the player and a mate, that are remembered
    float hit[2][FRIEND_HITS_MOST]; // how many seconds ago, the last one first
    // Of who shoots (stand.cpp).
    enum Post : uint8_t { FREE, ASIDE, HIDES, PEEKS } post; // on the way a step aside; behind something, or on the way there; beside it, to shoot
    enum Wants : uint8_t { NOTHING, LINE, STEP, COVER } wants; // what it looks for: a free line, another place, something to stand behind
    uint8_t tries, hides;   // places looked at, and beside the one that hides
    bool there, back, left; // at its post; has been behind it already; to which side it steps first
    float spot[3], peek[3]; // of the post: where it goes, and from where it shoots
    float stays, seen;      // seconds left there, and that it was seen there
    float none, nears;      // seconds until it looks for cover again, and that it goes nearer because no line was free
    float runs;             // seconds until it stops on its way to shoot
    float halts, asks;      // seconds that it still stops on the way to its post, for a shot; until it may ask again whether the line is free
    float aims;             // how high above the feet of its enemy its last shot went
    float stood, turn;      // seconds that it has stood in the open; where it began to look
};
static_assert(sizeof(Foe) == 320, "Foe must keep its 320-byte slot size");
enum class Blocked : uint8_t { NO, FRIEND, WALL };

struct Spark {
    enum Kind : uint8_t { DUST, EMBER, RED, SMOKE } kind;
    float at[3], speed[3], age, life, size, grow; // life 0: free
};
constexpr int SPARKS = 48;

// What is seen of a blast for some seconds (fireball.cpp): where, how old, how large, and which of many. Nothing in the game asks for it.
struct Fireball {
    float at[3], age, size; // size 0: free
    uint32_t which;
};
constexpr int FIREBALLS = 2, FIRE_SPRITES = 34;
constexpr float FIREBALL_LASTS = 3.2f;
constexpr float FIRE_COVERS = 7; // so many times the whole picture all of them cover at the most

struct Knocked { // a loose thing that a shot or a blow has set flying
    story::Form form; // 0: free
    float speed[3], from[3], age;
};
constexpr int KNOCKED = 6;

struct Flying { // something that has left a hand and has neither burst nor been taken up again
    story::Form item, by; // item 0: free
    enum State : uint8_t { FLIES, ROLLS, LIES } state;
    bool lit;             // its fuse burns
    float left;           // seconds of that
    float at[3], speed[3], age, turn; // speed: of what sticks somewhere, where it points
};
constexpr int FLYING = 12;

// One hit on somebody, when health and limb are worked out (limb_after).
struct LimbHit {
    story::Form who, by, weapon;
    uint8_t bone, part, limb;     // under the skin that was met; its place in the body's parts of the table for aimed fire, NO_PART: unknown; its condition, 0: none
    bool dead, dies, broken;      // was dead before; died of it; the limb was broken before this hit
    bool blast, critical;         // from a blast: no part, the way is from its middle
    float harm, left;             // what the hit takes, and the health that there was: what is over is harm - left
    float at[3], way[3];          // where, and the direction that it goes in, as long as 1
};
struct Battle {
    Arms arms;
    Foe foes[MAX_ACTORS]; // as many as there can be in People::list, and one
    Spark sparks[SPARKS];
    Fireball fireballs[FIREBALLS];
    Knocked knocked[KNOCKED];
    Flying flying[FLYING];
    int next_spark, next_mind;
    uint32_t cast;           // `rays` when the step began (law 11.38)
    int looks;               // of those, how many who shoots may still have for looking about, all together (stand.cpp)
    uint32_t random;
    story::Form met;         // what the player's last shot or blow hit; 0: nothing that has a name
    story::Form target;      // last person hit by the player (24.2)
    float target_left;       // seconds left to show name + health bar (3 s alive, 1 s dead)
    float target_health;     // 0 to 1
    bool target_dead;
    float hit_tag_left;      // seconds left for Critical / Sneak / limb-broken box (24.3, 1.5 s)
    uint8_t hit_tag;         // bit 0: critical, bit 1: from hiding, bit 2: a limb broke
    uint8_t hit_limb;        // story::LIMB_FIRST..LIMB_LAST, or 0x80 | broken-bitmask for multi-limb blasts (#192.1, #214)
    LimbHit limb;            // the last one, of anybody
    uint32_t shots, hits, hidden, rays; // hidden: hits from hiding; of the player; rays: of everybody, for counting what they cost
    uint32_t helped;         // 37.4: of the player's shots, those whose middle went to an enemy by the little help without the lock
    uint32_t borne;          // hits on the player
    uint32_t blasts;         // of everybody
};

// Seconds after which somebody who cannot find their enemy gives up.
constexpr float GIVES_UP = 14.0f;
// Seconds of flight without a blow after which who runs away from the player no longer keeps them from saving (law 12.28): they end in a corner, and see the player from there.
constexpr float LETS_SAVE = 20.0f;
constexpr int LOOKS = 6; // Battle::looks at the beginning of a step
constexpr uint32_t RAYS_MOST = 24; // of everybody in one step: a shot that needs more waits for the next one

struct Struck {
    enum What : uint8_t { NOTHING, ROOM, THING, PERSON } what; // PERSON: the player too
    bool head;
    story::Form form;
    float distance, at[3], normal[3];
    uint8_t bone = 0xff; // of somebody, under the skin that is met; 0xff: nobody knows
};
// The nearest that a line of `reach` meets, but for `by`. `spare`: so near beside somebody still counts. `loose` false: of things only what stands in the way.
// `never` is passed through.
Struck strike(Game &, const float from[3], const float dir[3], float reach, story::Form by, float spare = 0, bool loose = true, story::Form never = 0);
// What the level of difficulty makes of harm that `by`, or nobody, does to `who`. Once for each, where it is known: a hit, a blast, a fall.
float level_of(const Game &, story::Form by, story::Form who);
// It hits: what it costs, what is told to the story, and what is seen and heard.
void worn_told(Game &, story::Story::Worn, bool clothes); // a line when it matters
void strike_hits(Game &, const Struck &, story::Form by, const story::Weapon &, const story::Ammo *, float aimed = 0, float times = 1); // aimed: Hit::aimed; times: the damage
// The point of the skin nearest to the middle of each part of somebody, whose place in People::list is `place`, as they stand now. A bit for each part that has any.
uint8_t strike_parts(const Walker &, uint32_t place, const AimBody &, float at[AIM_PARTS][3]);
// 37.4: places of the skin of somebody near to the line from `from` along `dir`, the nearest first: at most `most`, none within `apart` of one
// before it; only those not farther aside than the angle `within` (a sine squared) and not beyond `reach`. `off`: how far aside each is.
// How many.
int strike_nearest(const Walker &, uint32_t place, const float *from, const float *dir, float within, float reach, float apart, float at[][3], float *off, int most);
// 37.4: the middle of the skin of somebody as they are posed now: the mean of its points.
bool strike_middle(const Walker &, uint32_t place, float middle[3]);
// 37.4: whether a thing of the room that can be seen and is not an open door comes nearer to the line from `from` along `dir` than `aside` (a sine
// squared, as `strike_nearest` tells it of a body's nearest place), and lies before `along` on it: nothing is done for who is behind it.
bool thing_nearer(const Game &, const float *from, const float *dir, float aside, float along);
bool aim_is_head(const ActorHeader *, const AimBody &, uint8_t part);
void hurt_from(Game &, const float *source); // records hurt = 1 and directional blow vector (null = sourceless)
void hit_target(Game &, story::Form who, bool critical = false, bool hides = false); // updates last person hit by the player (24.2, 24.3)
void knocked_step(Game &, float seconds);
void fling(Game &, story::Form thing, const float speed[3]); // a loose thing flies off

// What is thrown (blast.cpp). It leaves `from` along `dir`; false: too much flies already, and nothing has happened.
bool blast_throw(Game &, story::Form item, story::Form by, const float from[3], const float dir[3], float speed);
void blast_step(Game &, float seconds);
void blast_at(Game &, story::Form item, story::Form by, const float at[3], const float normal[3]); // it bursts here; `normal`: of what it touches, or null
void blast_show(const Game &, Scene &);
bool blast_waits(const Game &); // something flies, or its fuse burns
// What lies there and is the player's to take up again: the one that they look at; null: none.
Flying *blast_look(Game &);
int laid_look(const Game &); // the pile under the cross that the player has put down; -1: none
void laid_show(const Game &, Scene &);
// It is not lost: into the belongings with all that lies, of the player here, or of the player in this copy of the story's state.
void blast_leave(Game &);
void blast_keep(const Game &, story::State &copy);
float throw_speed(const Game &, const story::Throw &); // the player's, drawn back for as long as it helps
// How steeply, height by way, something with this speed is thrown that is to come down `far` away and `up` higher. False: it does not come so far.
bool lob(float speed, float falls, float far, float up, float &slope);
void sparks(Game &, Spark::Kind, const float at[3], const float normal[3], int count, float speed, float life, float size, float grow);
float chance(Battle &); // from 0 to 1

// One step of the player's weapon, and of what flies about. `busy`: a menu is open.
void weapon_step(Game &, const Input &, float seconds, bool busy);
void weapon_show(const Game &, Scene &);
void fireball_at(Battle &, const float at[3], float damage); // as large as it does harm; the oldest gives way
void fireballs_step(Battle &, float seconds);
void fireballs_show(const Battle &, const Glow &, Scene &);
// An aimed shot leaves: it does what `meant` says, or goes past that one. Nobody but enemies is struck.
void weapon_aimed(Game &, const Struck &meant, const float eye[3], bool hits, float critical);
// The same for a blow: the arm goes back (seconds until it lands), and then it lands. `times`, `fells`: of a special one (AimWeapon).
float weapon_swings(Game &);
void weapon_strikes(Game &, const Struck &meant, bool hits, float critical, float times, bool fells);
// What is thrown or launched leaves for `at`, in the lower of the two arcs that come down there. False: too much flies already, and it stays.
bool weapon_sends(Game &, const float eye[3], const float at[3]);
bool weapon_spares(Game &, const Struck &); // somebody who is no enemy and could still be hurt
// Where the line of a shot or a blow begins, the player's head in both views, and where it goes: to what lies under the cross.
void weapon_line(Game &, float reach, float from[3], float dir[3]);
// 37.4: a little help without the lock. Where the middle of a shot from `from` along `dir` of the reach `reach` goes: to the nearest place of an enemy's
// body that the line is within 1.5 degrees of and that can be seen. False: it stays where it is. `spare`: as the shot's. `from_pad`: what a bot writes is
// not helped. The lines cast to find the place are the shot's own: they are not among the 24 of a step (11.38).
bool weapon_helped(Game &, bool from_pad, const float from[3], const float dir[3], float reach, float spare, float to[3]);
bool weapon_can(const Game &); // the player may fight now
void weapon_resume(Game &, bool out); // after loading: what is wielded is in the hand, with the rounds that the story knows of

// For another room.
void minds_leave(Game &); // before the player goes to another room
void minds_clear(Battle &);
// Thinks for one of those who are here.
void minds_step(Game &, float seconds);
// The fight leads this step of somebody instead of their plan.
bool minds_lead(Game &, Walker &, float seconds);
// Something as loud as `act` (loudness of notice.h) that `by` has done: who would be an enemy hears it, as far as it goes.
void minds_hear(Game &, const float at[3], float act, story::Form by);
// Whether somebody who is here knows now that the player is there.
bool minds_see_me(Game &, const Walker &);
// How the most aware of those who matter stands to the player; NOT_ASKED: there are none.
story::Knows minds_know(const Game &);
// Four detection states for the crouch sign (24.10), matching the reference engine's priority order.
enum class Sneak : uint8_t { HIDDEN, DETECTED, CAUTION, DANGER };
Sneak minds_sneak(const Game &);
// Where who shoots at somebody at `at` stands. True: it is on the way there, or hides, and does not shoot now.
bool stand_step(Game &, Walker &, Foe &, const float at[3], float high, float seconds);
void stand_moves_on(Game &, const Walker &, Foe &, bool aside); // it has shot from here for a while; aside: if there is no cover, too
void stand_blocked(Foe &);                          // its line is not free
void muzzle_of(const Walker &, const float feet[3], const float at[3], float out[3]);
// What a shot from the muzzle of who stands at `feet` to the point `high` above `at` would meet.
Blocked stand_line(Game &, const Walker &, const Foe &, const float feet[3], const float at[3], float high);
// From where it stands: the chest, else the head, which `high` is then. At most four lines.
Blocked stand_aims(Game &, const Walker &, const Foe &, const float at[3], float &high);
void minds_face(Walker &, const float at[3], float seconds);
void minds_struck(Game &, story::Form who, story::Form by, float health);
void minds_stopped(Game &, story::Form who); // a guard has stopped its blow
void minds_show(const Game &, Scene &);

} // namespace play
