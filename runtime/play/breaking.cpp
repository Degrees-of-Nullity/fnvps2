// Pure rules implementation for destructible objects, damage stages, Cap Damage,
// burning self-damage, FIFO blast chains, once-only termination, and save/load snapshots
// (laws 68.7 to 68.10).
#include "breaking.h"

#include <algorithm>
#include <cmath>

namespace play {
namespace {

struct BlastQueue {
    BlastEvent items[MAX_BLAST_QUEUE];
    uint32_t head;
    uint32_t tail;
    uint32_t count;
};

void enqueue_blast(BlastQueue &q, uint16_t emitter_idx, float damage, float radius) {
    if (damage <= 0.0f || radius <= 0.0f) return;
    if (q.count >= MAX_BLAST_QUEUE) return;
    q.items[q.tail] = {emitter_idx, 0u, damage, radius};
    q.tail = (q.tail + 1u) % MAX_BLAST_QUEUE;
    ++q.count;
}

bool dequeue_blast(BlastQueue &q, BlastEvent &out) {
    if (q.count == 0u) return false;
    out = q.items[q.head];
    q.head = (q.head + 1u) % MAX_BLAST_QUEUE;
    --q.count;
    return true;
}

float dist3(const BreakObject &a, const BreakObject &b) {
    const float dx = a.pos_x - b.pos_x;
    const float dy = a.pos_y - b.pos_y;
    const float dz = a.pos_z - b.pos_z;
    return std::sqrt(dx * dx + dy * dy + dz * dz);
}

void log_order(BreakWorld &w, uint32_t obj_idx) {
    if (w.last_order_count < MAX_BREAK_OBJECTS) {
        w.last_order[w.last_order_count++] = obj_idx;
    }
}

// Law 68.7 & 68.9: apply damage to one object, obey Cap Damage, advance stages in ascending order,
// fire each stage at most once via fired_mask, and enqueue any resulting blasts.
uint32_t apply_hit(BreakWorld &w, uint16_t obj_idx, float amount, bool is_self_burn, BlastQueue &q) {
    if (obj_idx >= w.object_count || !std::isfinite(amount) || amount <= 0.0f) return 0u;
    BreakObject &obj = w.objects[obj_idx];
    if (obj.stage_count == 0u || obj.max_health <= 0.0f || !std::isfinite(obj.max_health)) return 0u;
    if (obj.destroyed != 0u && !is_self_burn) return 0u;

    const uint32_t n_stages = std::min<uint32_t>(obj.stage_count, MAX_STAGES_PER_OBJ);
    const float eps = 8e-6f * obj.max_health;
    const float before = obj.damage;
    float after = before + amount;

    // Law 68.7: STAGE_CAP_DAMAGE stops one hit crossing that stage's threshold.
    for (uint32_t s = 0; s < n_stages; ++s) {
        const DestrStage &st = w.stages[obj_idx][s];
        if ((st.flags & STAGE_CAP_DAMAGE) == 0u) continue;
        const float thresh = break_stage_threshold(obj.max_health, st.health_pct);
        if (before + eps < thresh && after + eps >= thresh) {
            after = thresh;
            break;
        }
    }
    obj.damage = after;

    uint32_t fired_here = 0u;
    bool logged = false;
    for (uint32_t s = 0; s < n_stages; ++s) {
        const uint8_t bit = static_cast<uint8_t>(1u << s);
        const DestrStage &st = w.stages[obj_idx][s];
        const float thresh = break_stage_threshold(obj.max_health, st.health_pct);
        if (obj.damage + eps < thresh) continue;
        if ((obj.fired_mask & bit) != 0u) continue;

        obj.fired_mask |= bit;
        obj.current_stage = static_cast<int8_t>(s);
        obj.model_damage_stage = st.damage_stage;
        if (st.model_id != 0u) obj.active_model_id = st.model_id;
        if ((st.flags & STAGE_DISABLE) != 0u) obj.disabled = 1u;
        if ((st.flags & STAGE_DESTROY) != 0u) obj.destroyed = 1u;

        if (st.blast_damage > 0.0f && st.blast_radius > 0.0f) {
            enqueue_blast(q, obj_idx, st.blast_damage, st.blast_radius);
            ++fired_here;
            ++w.total_blasts_fired;
            if (!logged) {
                log_order(w, obj_idx);
                logged = true;
            }
        }
    }
    return fired_here;
}

// Law 68.8 & 68.9: drain FIFO blast queue without recursion; never damage the emitter itself.
uint32_t drain_blasts(BreakWorld &w, BlastQueue &q) {
    uint32_t chained = 0u;
    BlastEvent ev{};
    while (dequeue_blast(q, ev)) {
        if (ev.emitter_idx >= w.object_count) continue;
        const BreakObject &em = w.objects[ev.emitter_idx];
        for (uint32_t i = 0; i < w.object_count; ++i) {
            if (i == ev.emitter_idx) continue; // Law 68.8: emitter never damaged by its own blast
            const BreakObject &target = w.objects[i];
            if (dist3(em, target) <= ev.radius) {
                chained += apply_hit(w, static_cast<uint16_t>(i), ev.damage, false, q);
            }
        }
    }
    return chained;
}

} // namespace

void break_init(BreakWorld &w) {
    w = BreakWorld{};
    for (uint32_t i = 0; i < MAX_BREAK_OBJECTS; ++i) {
        w.objects[i].current_stage = -1;
    }
}

float break_stage_threshold(float max_health, uint8_t health_pct) {
    if (!std::isfinite(max_health) || max_health <= 0.0f) return 0.0f;
    const float pct = health_pct > 100u ? 100.0f : static_cast<float>(health_pct);
    return max_health * (100.0f - pct) / 100.0f;
}

uint32_t break_damage_object(BreakWorld &w, uint16_t obj_idx, float amount) {
    w.last_order_count = 0u;
    BlastQueue q{};
    uint32_t fired = apply_hit(w, obj_idx, amount, false, q);
    fired += drain_blasts(w, q);
    return fired;
}

// Law 68.7 & 68.8: tick burning self-damage in ascending object index order.
uint32_t break_tick(BreakWorld &w, float dt) {
    if (!std::isfinite(dt) || dt <= 0.0f) return 0u;
    w.last_order_count = 0u;
    BlastQueue q{};
    uint32_t fired = 0u;
    for (uint32_t i = 0; i < w.object_count; ++i) {
        const BreakObject &obj = w.objects[i];
        if (obj.stage_count == 0u || obj.current_stage < 0) continue;
        const uint32_t cs = static_cast<uint32_t>(static_cast<uint8_t>(obj.current_stage));
        if (cs >= MAX_STAGES_PER_OBJ) continue;
        const float dps = w.stages[i][cs].self_damage_per_s;
        if (dps > 0.0f) {
            fired += apply_hit(w, static_cast<uint16_t>(i), dps * dt, true, q);
        }
    }
    fired += drain_blasts(w, q);
    return fired;
}

// Law 68.7: ClearDestruction restores the intact object.
void break_clear_destruction(BreakWorld &w, uint16_t obj_idx) {
    if (obj_idx >= w.object_count) return;
    BreakObject &obj = w.objects[obj_idx];
    obj.damage = 0.0f;
    obj.current_stage = -1;
    obj.model_damage_stage = 0u;
    obj.active_model_id = 0u;
    obj.destroyed = 0u;
    obj.disabled = 0u;
    obj.fired_mask = 0u;
}

// Law 68.10: save/load snapshot preserving fired_mask and blast counts.
void break_save(const BreakWorld &w, BreakSnapshot &snap) {
    snap = BreakSnapshot{};
    snap.object_count = std::min<uint32_t>(w.object_count, MAX_BREAK_OBJECTS);
    snap.total_blasts_fired = w.total_blasts_fired;
    for (uint32_t i = 0; i < snap.object_count; ++i) snap.objects[i] = w.objects[i];
}

void break_load(BreakWorld &w, const BreakSnapshot &snap) {
    w.object_count = std::min<uint32_t>(snap.object_count, MAX_BREAK_OBJECTS);
    w.total_blasts_fired = snap.total_blasts_fired;
    for (uint32_t i = 0; i < w.object_count; ++i) w.objects[i] = snap.objects[i];
}

} // namespace play
