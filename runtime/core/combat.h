// The fight in the workshop: clay figures that hunt the player, shots, pieces and smoke. Knows
// nothing of the console, so the PC tests run the same fight.
#pragma once
#include "model.h"
#include "nav.h"
#include "player.h"

constexpr int FIGHTERS = 4, LIMBS = 12, PELLETS = 24, PUFFS = 96;
constexpr int ROUNDS = 8;

// Where a part is: the directions of its own x, y and z, and its origin.
struct Frame {
    float axis[3][3];
    float at[3];
};

struct Piece {
    Frame frame;
    float speed[3], spin[3];
    bool still;
};

enum class Doing : uint8_t { AWAY, FORMING, HUNTING, AIMING, BROKEN };

struct Fighter {
    Player body;
    Doing doing;
    bool sees, moving;
    int shots;                       // left in this burst
    float health, time;              // time: in what it is doing
    float look, rest, side, turn_in; // seconds to the next look, shot, change of side
    float raise, aim, stride, hurt;  // pose: arm up 0 to 1, its pitch, walking phase, flinch
    Piece pieces[LIMBS];
};

struct Pellet {
    float at[3], speed[3], life; // life 0: free
};

enum class PuffKind : uint8_t { SMOKE, DUST, SPARK, GLOW };
struct Puff {
    float at[3], speed[3], age, life, size, grow; // life 0: free
    PuffKind kind;
};

struct Orders {
    Wish wish;
    bool fire, reload;
};

struct Combat {
    Player me;
    float health, hurt, since_hurt, down; // hurt: red flash 1 to 0; down: seconds since beaten
    int rounds;
    float reloading, cooldown, kick;      // kick: 1 to 0 after a shot
    int count, wave, broken, shots, hits;
    float between;                        // seconds to the next wave
    float goal_in;
    int next_puff;
    uint32_t random;
    bool safe;                            // for tests: the player takes no harm
    Fighter fighters[FIGHTERS];
    Pellet pellets[PELLETS];
    Puff puffs[PUFFS];
};

constexpr float RELOAD_TIME = 1.3f, SHOT_TIME = 0.24f, BEATEN_TIME = 3.0f;

// `count` figures; none makes it a walk.
void combat_start(Combat &c, const RoomHeader *room, Nav &nav, int count);
void combat_step(Combat &c, const RoomHeader *room, Nav &nav, const Orders &orders, float dt);
int combat_standing(const Combat &c);
// Plays by itself: for tests.
Orders combat_bot(const Combat &c, const RoomHeader *room, const Nav &nav);

// The frames of a figure's LIMBS parts, and which part each is.
extern const Part LIMB_PART[LIMBS];
void pose_fighter(const Fighter &f, Frame out[LIMBS]);
// The gun in the player's hands, in the camera's space: x ahead, y left, z up.
void pose_held(const Combat &c, Frame &out);
