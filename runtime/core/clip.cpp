#include "clip.h"

constexpr int CORNERS = 3 + CLIP_PLANES;

static float side(const Plane &p, const RoomVertex &v) {
    return p.n[0] * v.position[0] + p.n[1] * v.position[1] + p.n[2] * v.position[2] + p.d;
}

// Always from the inner to the outer end, so that triangles sharing an edge get the same point.
static RoomVertex cut(const RoomVertex &in, const RoomVertex &out, float t) {
    RoomVertex v;
    for (int i = 0; i < 3; i++) v.position[i] = in.position[i] + (out.position[i] - in.position[i]) * t;
    for (int i = 0; i < 2; i++) v.uv[i] = in.uv[i] + (out.uv[i] - in.uv[i]) * t;
    for (int i = 0; i < 4; i++) {
        const float a = float(int(in.color[i])), b = float(int(out.color[i]));
        v.color[i] = uint8_t(int(a + (b - a) * t + 0.5f));
    }
    return v;
}

int clip_triangle(const RoomVertex in[3], const Plane *planes, int count, RoomVertex out[CLIP_VERTICES]) {
    RoomVertex buffers[2][CORNERS];
    const RoomVertex *from = in;
    int n = 3, next = 0;
    for (int p = 0; p < count; p++) {
        float d[CORNERS];
        bool touched = false;
        for (int i = 0; i < n; i++) {
            d[i] = side(planes[p], from[i]);
            if (!(d[i] >= 0.0f)) touched = true;
        }
        if (!touched) continue;
        RoomVertex *to = buffers[next];
        int m = 0;
        for (int i = 0; i < n; i++) {
            const int j = i + 1 < n ? i + 1 : 0;
            if (d[i] >= 0.0f && m < CORNERS) to[m++] = from[i];
            // A corner exactly on the plane is already in the result.
            if (d[i] > 0.0f && d[j] < 0.0f && m < CORNERS) to[m++] = cut(from[i], from[j], d[i] / (d[i] - d[j]));
            if (d[i] < 0.0f && d[j] > 0.0f && m < CORNERS) to[m++] = cut(from[j], from[i], d[j] / (d[j] - d[i]));
        }
        if (m < 3) return 0;
        from = to;
        n = m;
        next ^= 1;
    }
    if (from == in) return CLIP_UNTOUCHED;
    int written = 0;
    for (int i = 2; i < n; i++) {
        out[written++] = from[0];
        out[written++] = from[i - 1];
        out[written++] = from[i];
    }
    return written;
}
