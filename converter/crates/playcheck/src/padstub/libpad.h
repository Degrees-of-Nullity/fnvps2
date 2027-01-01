// A stub of the console's library of the pad, as far as `runtime/ee/pad.cpp` asks of it. On the PC its place is taken by a fake
// (`shim_pad.cpp`): it says the sticks are where it was told, and that what it was told is held. The numbers of the buttons are those of
// the engine's own (`runtime/play/input.h`), for ease: `pad.cpp` maps one to the other.
#pragma once

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum { PAD_STATE_DISCONN = 1, PAD_STATE_FINDCTP1 = 3, PAD_STATE_STABLE = 5, PAD_MMODE_DUALSHOCK = 1, PAD_MMODE_LOCK = 2 };

enum {
    PAD_CROSS = 1,      PAD_CIRCLE = 2,     PAD_SQUARE = 4,     PAD_TRIANGLE = 8,   PAD_UP = 16,        PAD_DOWN = 32,
    PAD_LEFT = 64,      PAD_RIGHT = 128,    PAD_L1 = 256,       PAD_R1 = 512,       PAD_L2 = 1024,      PAD_R2 = 2048,
    PAD_L3 = 4096,      PAD_R3 = 8192,      PAD_START = 16384,  PAD_SELECT = 32768,
};

typedef struct padButtonStatus {
    uint8_t mode;
    uint16_t btns; // a button held reads as 0
    uint8_t ljoy_h, ljoy_v, rjoy_h, rjoy_v;
} padButtonStatus;

int padInit(int mode);
int padPortOpen(int port, int slot, void *data);
int padGetState(int port, int slot);
int padSetMainMode(int port, int slot, int mode, int lock);
int padRead(int port, int slot, padButtonStatus *status);
int padInfoAct(int port, int slot, int actuator, int info);
int padSetActAlign(int port, int slot, const char *align);
void padSetActDirect(int port, int slot, const char *act);

#ifdef __cplusplus
}
#endif
