// What the questions for ESBMC have in common: run.py.
#pragma once
#include <stdint.h>
#include <stdlib.h>
extern "C" {
void __ESBMC_assume(bool);
void __ESBMC_assert(bool, const char *);
unsigned nondet_uint();
}

inline void only(bool v) { __ESBMC_assume(v); }
#define law(v, what) __ESBMC_assert(v, what) // no function: ESBMC prints only words that stand in the call

// Any bytes, at most `most` of them, and not one byte of memory behind them.
template <class T> const T *any(uint32_t &size, uint32_t most) {
    size = nondet_uint();
    only(size >= 1 && size <= most);
    void *const p = malloc(size);
    only(p != nullptr);
    return static_cast<const T *>(p);
}
inline uint32_t below(uint32_t end) {
    const uint32_t i = nondet_uint();
    only(i < end);
    return i;
}
// With REACHED each question ends in what is wrong: when ESBMC does not say so, no file at all is accepted, and the laws above it say nothing.
inline void reached() {
#ifdef REACHED
    law(false, "reached");
#endif
}
