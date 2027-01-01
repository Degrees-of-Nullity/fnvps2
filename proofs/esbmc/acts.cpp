// What people do while they talk.
#include "core/acts.cpp"

#include "any.h"

int main() {
    uint32_t size;
    const auto *f = any<ActsHeader>(size, TABLE + 2 * sizeof(Act) + 2 * POSE * 2 + 2 * sizeof(ActLine) + 3);
    only(size < sizeof *f || (f->acts <= 2 && f->lines <= 2));
    if (acts_check(f, size)) return 0;
    const uint32_t act = acts_choose(f, ActTo(below(3)), below(ACT_MOODS), nondet_uint());
    law(act <= f->acts, "an act that is there");
    only(act > 0);
    const Act &a = acts_of(f, act);
    law(f->turn_offset + (a.first + a.poses) * POSE * 2 <= f->line_offset, "its poses lie in the file");
    reached();
}
