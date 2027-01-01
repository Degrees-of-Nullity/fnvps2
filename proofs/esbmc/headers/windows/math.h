// Only on Windows: ESBMC takes its own <math.h> from Microsoft's there, which has no fabsf for 32 bits. These are all that runtime/core uses; ESBMC knows what they do.
#pragma once
extern "C" {
float asinf(float);
float atan2f(float, float);
float ceilf(float);
float cosf(float);
float expf(float);
float fabsf(float);
float floorf(float);
float fmaxf(float, float);
float fminf(float, float);
float sinf(float);
float sqrtf(float);
}
