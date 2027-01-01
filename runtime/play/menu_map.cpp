// World map tab inside the Journal (format/loads.md, laws 30.1-30.4).
// Reads only metadata provided through Hud::map; stores zero bytes in Menus or saves.
#include "menu_inner.h"

#include <math.h>

namespace menu {

namespace {

constexpr int MAP_X = LEFT + INSIDE;
constexpr int MAP_Y = 78;
constexpr int MAP_W = 512;
constexpr int MAP_H = 256;
constexpr int LEGEND_Y = MAP_Y + MAP_H + 16;

// Computes the active view rectangle in world units.
// mode == 0: cropped WMAP area (or exterior cells when no WMAP); mode == 1: expanded full bounds covering all markers.
void view_bounds(const Story &s, const WmapView *mv, int mode, float &min_x, float &min_y, float &max_x, float &max_y) {
    if (mv && mv->max_x > mv->min_x && mv->max_y > mv->min_y) {
        min_x = mv->min_x;
        min_y = mv->min_y;
        max_x = mv->max_x;
        max_y = mv->max_y;
        if (mode & 1) {
            for (uint32_t i = 0; i < mv->marker_count; ++i) {
                const WmapMarker &mk = mv->markers[i];
                if (mk.x < min_x) min_x = mk.x;
                if (mk.x > max_x) max_x = mk.x;
                if (mk.y < min_y) min_y = mk.y;
                if (mk.y > max_y) max_y = mk.y;
            }
            const float px = (max_x - min_x) * 0.05f, py = (max_y - min_y) * 0.05f;
            min_x -= px, max_x += px, min_y -= py, max_y += py;
        }
        return;
    }
    // Vector fallback from PLACES squares belonging to an exterior world.
    bool any = false;
    const auto *places = rows_of<story::Place>(s, story::PLACES);
    for (uint32_t i = 0; i < count_of(s, story::PLACES); ++i) {
        if (!places[i].world || places[i].room == story::NO_ROOM) continue;
        const float x0 = float(places[i].x) * 4096.0f, y0 = float(places[i].y) * 4096.0f;
        if (!any) {
            min_x = x0, max_x = x0 + 4096.0f;
            min_y = y0, max_y = y0 + 4096.0f;
            any = true;
        } else {
            if (x0 < min_x) min_x = x0;
            if (x0 + 4096.0f > max_x) max_x = x0 + 4096.0f;
            if (y0 < min_y) min_y = y0;
            if (y0 + 4096.0f > max_y) max_y = y0 + 4096.0f;
        }
    }
    if (!any) {
        min_x = -4096.0f, max_x = 4096.0f, min_y = -4096.0f, max_y = 4096.0f;
    } else if (mode & 1) {
        const float cx = (min_x + max_x) * 0.5f, cy = (min_y + max_y) * 0.5f;
        min_x = cx - 122880.0f, max_x = cx + 122880.0f;
        min_y = cy - 61440.0f, max_y = cy + 61440.0f;
    }
}

void draw_grid(Pen &p, int x, int y, int w, int h) {
    p.plain(x, y, w, h, DARKER);
    for (int i = 1; i < 4; ++i) {
        p.plain(x + w * i / 4, y, 1, h, LINE);
        p.plain(x, y + h * i / 4, w, 1, LINE);
    }
}

void draw_arrow(Pen &p, int cx, int cy, float yaw, uint32_t col) {
    const float dx = cosf(yaw), dy = -sinf(yaw); // world +Y north -> screen -Y up
    for (int s = -2; s <= 4; ++s) {
        const int px = cx + int(dx * float(s) * 2.0f + 0.5f);
        const int py = cy + int(dy * float(s) * 2.0f + 0.5f);
        p.plain(px - 1, py - 1, 3, 3, col);
    }
    // Small side wings near tip for clear heading reading.
    const int tx = cx + int(dx * 8.0f + 0.5f), ty = cy + int(dy * 8.0f + 0.5f);
    const int lx = tx + int((-dx - dy * 0.7f) * 5.0f + 0.5f), ly = ty + int((-dy + dx * 0.7f) * 5.0f + 0.5f);
    const int rx = tx + int((-dx + dy * 0.7f) * 5.0f + 0.5f), ry = ty + int((-dy - dx * 0.7f) * 5.0f + 0.5f);
    p.plain(lx - 1, ly - 1, 2, 2, col);
    p.plain(rx - 1, ry - 1, 2, 2, col);
    p.plain(cx - 2, cy - 2, 5, 5, col);
}

} // namespace

void draw_map(Pen &p, const Hud &hud) {
    const WmapView *mv = hud.map;
    const int mode = p.m.side & 1;
    const int bx = MAP_X + (RIGHT - INSIDE - MAP_X - MAP_W) / 2;
    const int by = MAP_Y;
    float min_x = 0, min_y = 0, max_x = 0, max_y = 0;
    view_bounds(p.s, mv, mode, min_x, min_y, max_x, max_y);

    // Border around map viewport
    p.plain(bx - 2, by - 2, MAP_W + 4, MAP_H + 4, LINE);
    if (mv && mv->has_texture && mv->width > 0 && mv->height > 0 && !(mode & 1)) {
        quad_add(p.q, {int16_t(bx), int16_t(by), int16_t(MAP_W), int16_t(MAP_H), 0, 0, mv->width, mv->height, 0x80808080u, SHEET_MAP});
    } else {
        draw_grid(p, bx, by, MAP_W, MAP_H);
    }

    // Discovered and visible markers from WMAP metadata
    const char *nearest_name = nullptr;
    float nearest_d2 = 1e30f;
    if (mv && mv->markers) {
        for (uint32_t i = 0; i < mv->marker_count; ++i) {
            const WmapMarker &mk = mv->markers[i];
            if (!(mk.flags & WMAP_FLAG_VISIBLE)) continue;
            int mx = 0, my = 0;
            if (!wmap_project(min_x, min_y, max_x, max_y, mk.x, mk.y, bx, by, MAP_W, MAP_H, mx, my)) continue;
            bool disc = (mk.flags & WMAP_FLAG_DISCOVERED) != 0;
            if (hud.map_has_pos) {
                const float dx = mk.x - hud.map_px, dy = mk.y - hud.map_py;
                const float d2 = dx * dx + dy * dy;
                if (d2 <= WMAP_DISCOVER_DIST * WMAP_DISCOVER_DIST) disc = true;
                if (disc && d2 < nearest_d2) {
                    const char *nm = wmap_marker_name(*mv, i);
                    if (*nm) nearest_d2 = d2, nearest_name = nm;
                }
            }
            if (disc) p.plain(mx - 3, my - 3, 7, 7, TEAL);
            else {
                p.plain(mx - 3, my - 3, 7, 7, QUIET);
                p.plain(mx - 2, my - 2, 5, 5, DARKER);
            }
        }
    }

    // Active quest target marker
    if (hud.map_has_goal) {
        int gx = 0, gy = 0;
        wmap_project(min_x, min_y, max_x, max_y, hud.map_gx, hud.map_gy, bx, by, MAP_W, MAP_H, gx, gy);
        p.plain(gx - 5, gy - 1, 11, 3, CLAY);
        p.plain(gx - 1, gy - 5, 3, 11, CLAY);
    }

    // Player position and heading arrow
    if (hud.map_has_pos) {
        int px = 0, py = 0;
        wmap_project(min_x, min_y, max_x, max_y, hud.map_px, hud.map_py, bx, by, MAP_W, MAP_H, px, py);
        draw_arrow(p, px, py, hud.yaw, CREAM);
    }

    // Compact legend line below the viewport (plain UI words only).
    int lx = bx;
    p.plain(lx, LEGEND_Y + 6, 7, 7, CREAM);
    lx = p.write(lx + 12, LEGEND_Y, "You", 48, QUIET) + 12;
    p.plain(lx, LEGEND_Y + 6, 7, 7, TEAL);
    lx = p.write(lx + 12, LEGEND_Y, "Found", 64, QUIET) + 12;
    p.plain(lx, LEGEND_Y + 6, 7, 7, CLAY);
    lx = p.write(lx + 12, LEGEND_Y, "Goal", 48, QUIET) + 12;
    p.write(lx, LEGEND_Y, mode & 1 ? "Region view" : "Area view", 120, FAINT);
    if (nearest_name) p.right(bx + MAP_W, LEGEND_Y, nearest_name, 160, CREAM);
    else if (!mv) p.right(bx + MAP_W, LEGEND_Y, "Grid mode", 120, FAINT);
}

} // namespace menu
