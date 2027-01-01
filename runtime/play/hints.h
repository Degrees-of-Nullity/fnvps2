// Control hints (law 24.9): four for a fight, two for calm. Pure table + one clock per row; no console headers.
#pragma once
#include <stdint.h>

namespace play {

constexpr int FIGHT_HINTS = 6;
constexpr float HINT_SHOW = 6.0f, HINT_GAP = 20.0f, HINT_FORGET = 1200.0f, HINT_FIGHT_END = 5.0f;
constexpr uint8_t HINT_MOST = 3;

struct FightHints {
    float since[FIGHT_HINTS];     // seconds condition held while waiting
    float cooldown[FIGHT_HINTS];  // seconds remaining before hint may show again this fight
    float idle[FIGHT_HINTS];      // seconds of play since player last used this action
    float show_left;              // seconds left for `shown`
    float calm;                   // seconds since fighting ended
    uint8_t count[FIGHT_HINTS];   // times shown in this fight, those for calm since the game was begun or loaded (<= HINT_MOST)
    uint8_t done[FIGHT_HINTS];    // times performed toward learning
    uint8_t learned;              // bit i: row i learned
    uint8_t reminded;             // bit i: 20-min reminder already shown this fight
    uint8_t shown;                // 0: none, 1..6: active row + 1
    bool in_fight;
    bool enabled;                 // from Options::hints (default on)
    bool lock_enabled;            // from Options::lock && disc has aimed fire
    bool l2_pressed;              // Hint 4 only while L2 has never been pressed
};

struct HintInput {
    float dt;
    bool fighting; // an enemy is fighting the player
    bool blocked;  // page, pause, VATS, story note/hint, spoken line, away, LABEL, 24.2 bar, or Reload
    uint8_t cond;  // bit i: row i trigger condition holds
    uint8_t used;  // bit i: row i action used (resets idle clock)
    uint8_t done;  // bit i: progress toward learning row i (also clears active hint)
};

void hints_reset(FightHints &);
void hints_clear_fight(FightHints &);
uint8_t hints_step(FightHints &, const HintInput &);

} // namespace play
