/* Harness for port tests of functions that call other functions (LCS_PORT_TEST=1): the original and the port run on
 * the same memory with chosen callees replaced by recorders (FAKE). The recorded calls, the watched memory ranges and the
 * result have to agree. State is shared by all porttest_*.c files; game/porttest.c keeps its own copy of this scheme. */
#ifndef PORTTEST_FX_H
#define PORTTEST_FX_H
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "rt.h"

#define G_BASE 0x200000000ull
#define GOT_(slot) M64(G_BASE + (slot)) /* address stored in a GOT slot of libGame */

struct fx_state {
    int on;           /* 1 while a test run records: fakes replace their callees */
    uint32_t seed;    /* same seed for both runs, so fx_next() gives fakes the same answers */
    int n;
    uint64_t log[4096];
    uint64_t x[8];    /* arguments for the next fx_twice(): x0..x7 */
    float s[8];       /* and s0..s7 */
    int failures;
};
extern struct fx_state fx;

/* Ports that other tests replace with a recorder call porttest_faked() first (they cannot be FAKEd: the port owns the
 * symbol). porttest_real names the one under test, which then runs for real. */
extern uint32_t porttest_real;
extern uint64_t porttest_streaming, porttest_releases;
int porttest_faked(uint32_t address, CPU *c);
/* The same for ports that have their own tests elsewhere: replaced only while porttest_stream runs. */
extern int porttest_stream_active;
extern int porttest_rsl_active;
extern int porttest_area_active;
int porttest_matrix_faked(uint32_t address, CPU *c);
extern uint64_t porttest_ltm; /* what a recorded RslNodeGetLTM answers */
int porttest_stream_faked(uint32_t address, CPU *c);

void fx_note(uint64_t v);                 /* append to the call log */
uint32_t fx_next(void);                   /* pseudo random, repeatable between the two runs */
void fx_bytes(uint64_t at, int n);        /* log a hash of n bytes */
void fx_reset_ranges(void);
void fx_watch(uint64_t at, int n);        /* memory that the function may write: restored before each run and compared */
void fx_twice(CPU *c, void (*orig)(CPU *), void (*port)(CPU *), uint32_t entry, int result_bits); /* 0, 32, 64, or -32 for s0 */

unsigned fx_rnd(unsigned n);
float fx_anyf(float lo, float hi);        /* random float in the range, with 0, 1 and the ends more often */
void fx_noise(uint64_t at, int n);        /* random bytes */

/* A recorder for a callee. The address must be in `hooks` of game/patches.toml and must not be ported; define each
 * callee once across all files. */
/* the running test may answer for a callee that another file records (porttest_game.c) */
int porttest_game_fake(uint32_t addr, CPU *c);
#define FAKE(addr, ...) \
    extern void G_##addr##_orig(CPU *c); \
    void G_##addr(CPU *c) { \
        if (!fx.on) { G_##addr##_orig(c); return; } \
        if (porttest_game_fake(0x##addr, c)) return; \
        fx_note(0x##addr); \
        __VA_ARGS__ \
    }
#define FX_TEST(addr, bits) \
    do { \
        extern void G_##addr##_orig(CPU *), G_##addr(CPU *); \
        fx_twice(c, G_##addr##_orig, G_##addr, 0x##addr, bits); \
    } while (0)
#define FX_ARGS(a0, a1, a2, a3) (fx.x[0] = (uint64_t)(a0), fx.x[1] = (uint64_t)(a1), fx.x[2] = (uint64_t)(a2), fx.x[3] = (uint64_t)(a3))

#endif
