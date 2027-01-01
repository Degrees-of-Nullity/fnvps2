// Acts, version 1, as they lie in memory: what people do with their upper bodies while they talk. See format/acts.md.
#pragma once
#include "skin.h"

constexpr uint32_t ACT_BONES = 14, ACT_MOODS = 7, ACT_ROW = 32;
struct ActsHeader {
    char magic[4]; // ACTS
    uint32_t version, acts, lines, bones, turn_offset, line_offset, zero;
};
enum class ActTo : uint8_t { PLAYER, SOMEBODY, SITTING }; // who sits has rows of their own
struct Act {
    uint32_t first; // pose, of all
    uint16_t poses;
    uint8_t loops, sits; // loops: until the line ends
    float rate;          // poses a second
    uint32_t zero;
};
struct ActLine { // of a clip of SPEECH.DAT
    uint8_t act, mood; // act: that the line names, from 1; 0: none
};
static_assert(sizeof(ActsHeader) == 32 && sizeof(Act) == 16 && sizeof(ActLine) == 2);

// A message when a file of `size` bytes is damaged, otherwise null.
const char *acts_check(const ActsHeader *, uint32_t size);
const Act &acts_of(const ActsHeader *, uint32_t act); // from 1
const ActLine *acts_line(const ActsHeader *, uint32_t clip); // null: there is none
uint32_t acts_choose(const ActsHeader *, ActTo, uint32_t mood, uint32_t chance); // an act from 1; 0: none
// The turns `seconds` after the start; after its end the last ones.
void acts_sample(const ActsHeader *, const Act &, float seconds, float out[ACT_BONES][4]);
// The shortest way from one turn to another, 0 to 1.
void turn_between(const float *from, const float *to, float part, float out[4]);
// Moves a pose towards these turns: 0 leaves every joint as it is.
void acts_apply(const ActorHeader *, const float turns[ACT_BONES][4], float weight, Joint *pose);
