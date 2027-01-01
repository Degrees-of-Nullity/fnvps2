// Plain C ABI wrappers for runtime/core/ragdoll.h (tests/ragdoll.rs).
#include "ragdoll.h"

#include <stddef.h>
#include <stdint.h>

extern "C" {

uint32_t core_ragdoll_size() { return uint32_t(sizeof(Ragdoll)); }

bool core_ragdoll_start(Ragdoll *r, const RoomHeader *room, const RagdollBox *boxes, int box_count, const float middle[3],
                        const RagdollInput *points, const RagdollPush *push) {
    const RagdollSolids solids{boxes, box_count};
    const RagdollPush none{{0.0f, 0.0f, 0.0f}, {0.0f, 0.0f, 0.0f}};
    return ragdoll_start(*r, room, solids, middle, points, push ? *push : none);
}

void core_ragdoll_toss(Ragdoll *r, float up) { ragdoll_toss(*r, up); }

void core_ragdoll_step(Ragdoll *r, const RoomHeader *room, const RagdollBox *boxes, int box_count, float dt) {
    const RagdollSolids solids{boxes, box_count};
    ragdoll_step(*r, room, solids, dt);
}

int core_ragdoll_step_limited(Ragdoll *r, const RoomHeader *room, const RagdollBox *boxes, int box_count, float dt, int max_steps) {
    const RagdollSolids solids{boxes, box_count};
    return ragdoll_step_limited(*r, room, solids, dt, max_steps);
}

bool core_ragdoll_rests(const Ragdoll *r) { return ragdoll_rests(*r); }

bool core_ragdoll_strength(int set, int on) {
    if (set) RAGDOLL_STRENGTH_ON = on != 0;
    return RAGDOLL_STRENGTH_ON;
}

bool core_ragdoll_b4(int set, int on) {
    if (set) RAGDOLL_B4_ON = on != 0;
    return RAGDOLL_B4_ON;
}

} // extern "C"
