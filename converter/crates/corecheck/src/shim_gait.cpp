// Plain C names for the tests of runtime/core/gait.{h,cpp}.
#include "gait.h"

extern "C" {
bool core_gait_join(const ActorHeader *actor, const Joint *lower, const Joint *upper, float hip, Joint *out) {
    return gait_join(actor, lower, upper, hip, out);
}
bool core_gait_air_moment(const ActorHeader *actor, float *seconds) {
    return gait_air_moment(actor, *seconds);
}
uint16_t core_gait_air_code(const ActorHeader *actor) { return gait_air_code(actor); }
float core_gait_air_decode(const ActorHeader *actor, uint16_t code) { return gait_air_decode(actor, code); }
}
