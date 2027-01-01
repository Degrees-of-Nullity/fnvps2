// The numbers of land_start and land_haze_start (world.vsm): textured triangles whose light comes from a normal in each corner.
//   colour = 128 * hue * brightness * (ambient + sun * max(0, normal . towards)) * tint, at most 255; 128 is the texture as it is
// In a corner lie whole numbers, normal * 127 and brightness * 64. The program does not divide by them: that is done here, once.
//   1 / 127 is in LAND_TOWARDS, 128 / 64 in LAND_AMBIENT and LAND_SUN.
#pragma once

#include <stdint.h>

// Quadwords of VU1's data memory. From TOP, in the batch's own buffer, because they differ from thing to thing:
constexpr uint32_t LAND_MATRIX_QWORD = 440; // four columns, as constants() writes them to 0 for the other programs
constexpr uint32_t LAND_TOWARDS_QWORD = 444; // x y z -
// Absolute, once a picture and only while VU1 stands still, as 4 to 7 and the tags of the haze:
constexpr uint32_t LAND_AMBIENT_QWORD = 510, LAND_SUN_QWORD = 511; // r g b -

struct LandLight {
    float ambient[4], sun[4]; // LAND_AMBIENT and LAND_SUN; the fourth number is not read
};
// 1.0 is the texture as it is, with a hue of 1 1 1, brightness 64 and a tint of 1 1 1. Nothing may be negative.
constexpr LandLight land_light(const float (&ambient)[3], const float (&sun)[3]) {
    constexpr float SCALE = 128.0f / 64.0f;
    return {{ambient[0] * SCALE, ambient[1] * SCALE, ambient[2] * SCALE, 0.0f}, {sun[0] * SCALE, sun[1] * SCALE, sun[2] * SCALE, 0.0f}};
}

struct LandTowards {
    float to[4]; // LAND_TOWARDS; the fourth number is not read
};
// `towards`: of length 1, from the shape to the sun, in the axes in which its normals are.
constexpr LandTowards land_towards(const float (&towards)[3]) {
    return {{towards[0] / 127.0f, towards[1] / 127.0f, towards[2] / 127.0f, 0.0f}};
}
