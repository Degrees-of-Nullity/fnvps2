// The table of aimed fire (AIMD): every weapon, part, body, and bone map index lies inside the file.
#include "play/aimed.cpp"

#include "any.h"

int main() {
    uint32_t size;
    const auto *f = any<play::AimHeader>(size, sizeof(play::AimHeader) + 2 * sizeof(play::AimWeapon) + 2 * sizeof(play::AimPart) + 2 * sizeof(play::AimBody));
    only(size < sizeof *f || (f->weapons <= 2 && f->parts <= 2 && f->bodies <= 2));
    if (play::aim_check(f, size)) return 0;
    if (!f->weapons || !f->parts || !f->bodies) return 0;
    const uint64_t need = sizeof(play::AimHeader) + uint64_t(f->weapons) * sizeof(play::AimWeapon) +
                          uint64_t(f->parts) * sizeof(play::AimPart) + uint64_t(f->bodies) * sizeof(play::AimBody);
    law(need <= size && f->bytes == need, "every table fits inside the file without 32-bit wrap");
    const uint32_t bi = below(f->bodies);
    const play::AimBody &b = play::aim_bodies(f)[bi];
    law(uint64_t(b.first) + b.parts <= f->parts && b.parts >= 1 && b.parts <= play::AIM_PARTS, "a body's parts lie in the parts table");
    const uint32_t k = below(ACTOR_BONES);
    law(b.of[k] == play::NO_PART || (k < b.bones && b.of[k] < b.parts), "a bone maps to a valid part or none");
    reached();
}
