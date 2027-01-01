// Where one can walk: squares of floor and which neighbours can be reached, found by letting the
// player's own movement walk from each to the next. One floor only: of two squares above each
// other, the one reached first counts.
#pragma once
#include "player.h"

constexpr int NAV_CELLS = 4096;
constexpr uint16_t NAV_FAR = 0xffff;

struct Nav {
    float origin[2], cell;
    int across, down, reached;
    float height[NAV_CELLS];
    uint8_t links[NAV_CELLS];     // bits 0 to 3: +x, +y, -x, -y
    uint8_t known[NAV_CELLS];
    uint16_t distance[NAV_CELLS]; // steps to the goal, NAV_FAR when there is no way
    uint16_t queue[NAV_CELLS];
};

// `from`: a place that belongs to it; null: where the room begins.
void nav_build(Nav &nav, const RoomHeader *room, const float *from = nullptr);
int nav_cell(const Nav &nav, const float at[3]); // -1 outside
void nav_centre(const Nav &nav, int cell, float out[3]);
// Measures every square's way to `goal`, into NAV_CELLS distances. One call serves any number of walkers. False: nobody can stand there.
bool nav_goal(Nav &nav, const float goal[3], uint16_t *distance);
inline void nav_goal(Nav &nav, const float goal[3]) { nav_goal(nav, goal, nav.distance); }
// Which way to walk from `at`; false when there is no way.
bool nav_way(const Nav &nav, const uint16_t *distance, const float at[3], float dir[2]);
inline bool nav_way(const Nav &nav, const float at[3], float dir[2]) { return nav_way(nav, nav.distance, at, dir); }
