// Test shim for outdoor haze constants, colour, and chain inspection helpers.
#include "chain.h"
#include "daylight.h"
#include "haze.h"
#include "writer.h"

#include <string.h>

extern "C" {

float haze_test_slope() { return HAZE_SLOPE; }
float haze_test_base() { return HAZE_BASE; }
float haze_test_near() { return HAZE_NEAR; }
float haze_test_far() { return HAZE_FAR; }
float haze_test_shoot_max() { return HAZE_SHOOT_MAX; }
float haze_test_fog(float w) { return haze_fog(w); }
void haze_test_color(float hour, uint8_t out[3]) { day_haze_color(hour, out); }
uint32_t haze_test_hash_tag(bool blend) { return haze_tag_high(blend); }
uint32_t haze_test_regs() { return HAZE_REGISTERS; }

}
