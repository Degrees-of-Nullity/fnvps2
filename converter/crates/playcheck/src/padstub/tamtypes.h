// A stub of the console's types, as far as `runtime/ee/system.h` asks of them.
#pragma once

#ifdef _MSC_VER // runtime/ee/system.h and pad.cpp as they are: an array without a length at the end of a struct, and a byte of 255 as a char
#pragma warning(disable : 4200 4310)
#endif

#include <stdint.h>

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;
