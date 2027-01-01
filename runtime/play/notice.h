// How well somebody notices somebody else, as one number. Only sums; who is asked for whom, and what is in the way, is for others
// (minds.cpp). The formula is the original's as NVForever worked it out, its numbers come from the file (story::NOTICE_BASE and what follows).
#pragma once
#include "file.h"

namespace play {

struct Noticing {
    // Who looks and listens.
    float perception, level;
    bool sees_in_dark, alert, asleep, busy; // busy: fights somebody else
    // Who is looked at.
    float sneak, its_level;
    float weight;                 // of what is worn on the body
    uint8_t armour;               // story::Item::body
    float loud;                   // how loud its steps are: 1 as a person's
    bool unseen;                  // something makes it invisible
    bool moves, runs, sneaks;
    float act;                    // the sound of a shot or a blow just now; 0: none
    // Between them.
    float far;
    bool outdoors, clear, ahead;  // clear: nothing solid between; ahead: where the first one looks
    float light;                  // on the second, 0 to 100
};
float notice(const float *settings, const Noticing &);
// Whether who has fought somebody for `since` seconds leaves them for somebody else, by how well they notice both and how far away both are.
bool turns_to(float value, float far, float other, float other_far, float since);
// Farther than this nobody notices anything.
inline float notice_reach(const float *settings, bool outdoors) { return settings[story::NOTICE_REACH] * (outdoors ? settings[story::NOTICE_OUTDOORS] : 1); }
// How loud a weapon is (story::Weapon::sound).
inline float loudness(const float *settings, uint16_t sound) { return sound >= story::SOUND_LOUD && sound <= story::SOUND_SILENT ? settings[story::NOTICE_LOUD + sound - story::SOUND_LOUD] : 0; }

enum class Aware : uint8_t { HIDDEN, NOTICED, SEEN };
inline Aware aware(const float *settings, float value) {
    return value > settings[story::NOTICE_SEEN] ? Aware::SEEN : value > settings[story::NOTICE_NOTICED] ? Aware::NOTICED : Aware::HIDDEN;
}

} // namespace play
