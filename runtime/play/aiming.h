// Aimed fire while a story is played (aimed.h has its numbers): L2 stops the world, an enemy and parts of them are chosen, and the shots leave
// at half speed. Everything new hangs on that button and on points that were spent: who never presses it plays the same game (law 23.1).
// The states and their rules are those of proofs/tla/Aim.tla; aiming.cpp names a rule (V-..) where it keeps it.
#pragma once
#include "aimed.h"
#include "framed.h"
#include "people.h"

namespace play {

struct AimEnemy {
    story::Form who;
    const AimBody *body;
    uint8_t place;        // in People::list
    uint8_t skin;         // a bit for each part that there is skin of
    enum Is : uint8_t { UNKNOWN, FREE, HIDDEN } is; // whether anything of it can be hit
    float side, off;      // to the right by the way ahead, and how far from the cross
    float at[AIM_PARTS][3], chance[AIM_PARTS]; // percent; 0: hidden, or too far away
};
struct Aiming {
    enum State : uint8_t { OFF, DRAWS, LOOKS, CHOOSES, PLAYS } state; // DRAWS: the weapon is on its way into the hand; LOOKS: the world
                          // stands already, and nobody who can be hit has been found yet
    uint8_t count, enemy, part; // enemy == count: none is chosen yet
    uint8_t next, left;   // PLAYS: the shot in turn, and how often it still shoots; 0: it has not begun. Of a blow 1 while it is on its way
    story::Form weapon;   // the one that L2 was pressed with
    bool behind;          // PLAYS: the picture is the one from behind the player
    story::Form seen;     // PLAYS: for whom that was decided
    story::Form prefer;   // locked target from F2 chosen first on open (#79.4)
    float since, wait;    // seconds in this state; until the next shot
    float holds;          // PLAYS: seconds of the world for which the last hit is still looked at, and nothing leaves
    Framed framed;        // PLAYS: how that is seen
    story::Form shown;    // PLAYS: for whom the last roll was
    uint8_t struck;       // and at which part
    bool rolled;          // PLAYS: the shot in turn has had one
    bool runs;            // PLAYS: the player runs up to who is to be struck
    float late;           // seconds that the shot in turn has waited for the weapon, or for the player to be there
    float shut;           // seconds that this queue has waited for who stepped behind something
    float sent;           // seconds that its end has waited for what was thrown or launched; below 0: that has just gone off
    float was[3];         // the feet of the one in turn, in the last step
    float went[3];        // and their speed
    float turned, open;   // from 0 to 1: from one view to the next; the view has come closer
    float from[2], to[2]; // yaw and pitch
    float feet[3];
    AimQueue queue;
    AimEnemy enemies[PEOPLE]; // from left to right
    uint32_t rolls, hits; // for tests
    enum Lost : uint8_t { GONE, SPENT, SHUT, TOO_LATE, BROKEN, WAYS }; // whom it was for; its points or rounds; the way there; the weapon; all of it
    uint32_t lost[WAYS];  // for tests: queued shots that never left, by what was missing
    float told;           // the sum of the chances of all rolls, in percent
};
constexpr float AIM_SLOW = 0.5f, AIM_SLOWER = 0.25f, AIM_SLOWEST = 0.2f; // the world's speed while the shots leave, hit, and for the last one or one that kills

// What the player presses is for the shots, and the world goes slower.
inline bool aiming_plays(const Aiming &a) { return a.state == Aiming::PLAYS; }
inline float aiming_speed(const Aiming &a) { return !aiming_plays(a) ? 1.0f : a.holds <= 0 ? AIM_SLOW : a.framed.how == Framed::LAST ? AIM_SLOWEST : AIM_SLOWER; }
// The picture is led by this, and seen from the eyes unless `behind` says otherwise.
inline bool aiming_sees(const Aiming &a) { return a.state >= Aiming::LOOKS; }
// The table or the shots have taken over the picture; while it LOOKS the picture from before stays (#243.2).
inline bool aiming_shows(const Aiming &a) { return a.state >= Aiming::CHOOSES; }
// After everybody has moved. `busy`: a page is open; `still`: the world stands.
void aiming_step(Game &, const Input &, float seconds, bool busy, bool still);
void aiming_hour(Game &, float seconds);
void aiming_off(Game &);
bool aiming_could(Game &); // L2 would open it now
void aiming_gather(Game &, float reach); // shared with F2 lock (#79.4)
void aiming_look_at(Game &, AimEnemy &); // shared with F2 lock (#79.4)
bool aiming_sees_slot(Game &, int slot, story::Form who, const float eye[3]); // 1 ray for F2 held sight check
bool aiming_alive(const Game &, int slot, story::Form who); // reuses dead() + minds_me() for F2
float aiming_reach(const Game &, const story::Weapon &);
void aiming_view(const Game &, float &yaw, float &pitch, float &closer);
void aiming_tell(Game &); // to the page and the display while walking
void aiming_show(const Game &, uint32_t place, Actor &); // the chosen part of the body in that place of People::list shines
// The part of a hit on the player that counts now.
float aiming_borne(const Game &);
// PLAYS: who is shot at, or was just hit; 0: nobody.
story::Form aiming_whom(const Game &);

} // namespace play
