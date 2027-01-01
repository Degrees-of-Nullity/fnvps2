// Memory for a function while it runs, too much for the console's stack. On the PC, where tests play several games at once, each thread has
// its own.
#pragma once

#ifdef _EE
#define SCRATCH static
#else
#define SCRATCH static thread_local
#endif
