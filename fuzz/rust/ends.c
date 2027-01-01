/* What a linker for Windows does not make by itself: where the tables of the coverage begin and end. As compiler-rt has it. */
#include <stdint.h>
#pragma section(".SCOV$CA", read, write)
#pragma section(".SCOV$CZ", read, write)
#pragma section(".SCOVP$A", read)
#pragma section(".SCOVP$Z", read)
__declspec(allocate(".SCOV$CA")) uint64_t __start___sancov_cntrs = 0;
__declspec(allocate(".SCOV$CZ")) uint8_t __stop___sancov_cntrs = 0;
__declspec(allocate(".SCOVP$A")) const uint64_t __start___sancov_pcs = 0;
__declspec(allocate(".SCOVP$Z")) const uint64_t __stop___sancov_pcs = 0;
