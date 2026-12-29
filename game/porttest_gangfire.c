/* Port tests for CGangs, CExplosion and CFireManager (engine/src/gangfire.rs), run once at start-up: the original and
 * the port run on the same random memory, with Random, the audio and the CFire callees replaced by recorders. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define COUNT_OF(a) ((int)(sizeof(a) / sizeof *(a)))

static int on;
int porttest_gangfire_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on || addr != 0x2e0ae8) return 0;
    fx_note(addr);
    c->x[0] = fx_next();
    return 1;
}

FAKE(339598, fx_note(c->x[0]);)                  /* CFire::ProcessFire */
FAKE(33a08c, fx_note(c->x[0]); M8(c->x[0]) = 0;) /* CFire::Extinguish */

static uint8_t manager[8 + 40 * 0x40], point[16], out[8];

static float near_(void) { return (float)((int)fx_rnd(9) - 4); } /* a small grid, so that the limits are hit exactly */

void porttest_gangfire(CPU *c) {
    uint64_t cops = GOT_(0x7fb5b8), gangs = GOT_(0x7f9b98), explosions = G_BASE + 0x9cc4d0;
    static uint8_t keep_cops[9], keep_gangs[0xd8], keep_explosions[48 * 0x48];
    uint32_t keep_audio = M32(G_BASE + 0x81a790);
    memcpy(keep_cops, (void *)cops, sizeof keep_cops);
    memcpy(keep_gangs, (void *)gangs, sizeof keep_gangs);
    memcpy(keep_explosions, (void *)explosions, sizeof keep_explosions);
    on = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(cops, 9);
        fx_noise(gangs, 0xd8);
        for (int i = 0; i < 9; i++)
            if (fx_rnd(2)) M8(gangs + i * 0x18 + 0xc) = 0xff;
        fx_noise(explosions, 48 * 0x48);
        for (int i = 0; i < 48; i++) {
            uint64_t e = explosions + i * 0x48;
            M32(e) = fx_rnd(3);
            MF32(e + 4) = near_(), MF32(e + 8) = near_(), MF32(e + 0xc) = near_();
            M8(e + 0x34) = fx_rnd(3) == 0;
        }
        fx_noise(AT(manager), sizeof manager);
        for (int i = 0; i < 40; i++) {
            uint64_t f = AT(manager) + 8 + i * 0x40;
            M8(f) = fx_rnd(2), M8(f + 1) = fx_rnd(2);
            MF32(f + 4) = near_(), MF32(f + 8) = near_(), MF32(f + 0xc) = near_();
        }
        MF32(AT(point)) = near_(), MF32(AT(point) + 4) = near_(), MF32(AT(point) + 8) = near_();

        fx_reset_ranges();
        fx_watch(cops, 9);
        fx_watch(gangs, 0xd8);
        fx_watch(explosions, 48 * 0x48);
        fx_watch(AT(manager), sizeof manager);
        fx_watch(AT(out), sizeof out);
        fx_watch(G_BASE + 0x81a790, 4);
        memset(fx.s, 0, sizeof fx.s);

        uint32_t type = fx_rnd(20), gang = fx_rnd(9), index = fx_rnd(48) | (fx_rnd(2) << 8), script = fx_rnd(40);
        FX_ARGS(type, fx_rnd(512), 0, 0);
        FX_TEST(419140, 0);
        FX_TEST(419164, 32);
        FX_ARGS(gang, rand(), rand(), 0);
        FX_TEST(4191ac, 0);
        FX_TEST(41926c, 0);
        FX_TEST(41928c, 0);
        FX_TEST(4192a8, 0);
        FX_TEST(4192e8, 32);

        FX_ARGS(index, 0, 0, 0);
        FX_TEST(505a98, 32);
        FX_TEST(505ab4, 0);
        FX_TEST(505ad0, 32);
        FX_TEST(505aec, 32);
        FX_TEST(505b08, 64);
        FX_TEST(5059d4, 0);
        for (int i = 0; i < 6; i += 2) {
            float a = near_(), b = near_();
            fx.s[i] = a < b ? a : b, fx.s[i + 1] = a < b ? b : a;
        }
        FX_ARGS(fx_rnd(3), 0, 0, 0);
        FX_TEST(507020, 32);
        fx.s[0] = (float)fx_rnd(6);
        FX_ARGS(point, 0, 0, 0);
        FX_TEST(5070a8, 0);

        FX_ARGS(manager, point, out, 0);
        FX_TEST(339554, 0);
        FX_TEST(339a8c, 64);
        fx.s[0] = (float)fx_rnd(4), fx.s[1] = fx.s[0] + (float)fx_rnd(6);
        FX_TEST(339b18, 64);
        fx.s[0] = (float)fx_rnd(6);
        FX_TEST(33a168, 0);
        FX_ARGS(manager, script, 0, 0);
        FX_TEST(33a610, 32);
        FX_TEST(33a628, 0);
        FX_TEST(33a654, 0);
    }
    on = 0;
    memcpy((void *)cops, keep_cops, sizeof keep_cops);
    memcpy((void *)gangs, keep_gangs, sizeof keep_gangs);
    memcpy((void *)explosions, keep_explosions, sizeof keep_explosions);
    M32(G_BASE + 0x81a790) = keep_audio;
    rt_log("porttest: 3000 rounds of the gang, explosion and fire ports done, %d failures\n", fx.failures - failures);
}
