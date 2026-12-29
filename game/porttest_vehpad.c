/* Port tests for the small functions of CVehicle and CPad (engine/src/vehpad.rs). */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

FAKE(54e374, fx_note(c->x[0]); fx_note((uint32_t)c->x[1] & 1);) /* Touchscreen::ShowTouchSkipCutscene */
FAKE(54e388, fx_note(c->x[0]); fx_note((uint32_t)c->x[1] & 1);) /* Touchscreen::SetMissionAvailable */

static uint8_t this_[0x400], a_[16], b_[16];
static uint64_t screen;

void porttest_vehpad(CPU *c) {
    uint64_t step = GOT_(0x7f91e8), law = GOT_(0x7faea0);
    uint32_t keep_step = M32(step), keep_law = M32(law);
    uint64_t keep_screen = GOT_(0x7f9210);
    GOT_(0x7f9210) = AT(&screen);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(this_), sizeof this_);
        static const int flags[] = { 0x290, 0xdd };
        for (int i = 0; i < 2; i++)
            if (fx_rnd(2)) this_[flags[i]] = 0;
        static const int words[] = { 0x0a, 0x28, 0x2a, 0x3e, 0x5e };
        for (int i = 0; i < 5; i++)
            if (fx_rnd(2)) M16(AT(this_) + words[i]) = 0;
        for (int i = 0; i < 8; i++)
            if (fx_rnd(20)) M64(AT(this_) + 0x250 + 8 * i) = 0;
        for (int i = 0; i < 3; i++) MF32(AT(a_) + 4 * i) = fx_anyf(-3, 3), MF32(AT(b_) + 4 * i) = fx_anyf(-3, 3);
        MF32(step) = fx_anyf(0, 3);
        M32(law) = rand();
        screen = fx_rnd(3) ? AT(b_) : 0;

        fx_reset_ranges();
        fx_watch(AT(this_), sizeof this_);
        fx_watch(law, 4);
        memset(fx.s, 0, sizeof fx.s);
        FX_ARGS(this_, fx_rnd(3) * 0x80, a_, b_);
        FX_TEST(4d8dcc, 0);
        FX_TEST(4e37a0, 0);
        FX_TEST(4e37a4, 0);
        FX_TEST(4e713c, 0);
        FX_TEST(4e7160, 0);
        FX_TEST(4e716c, 0);
        FX_TEST(4e71a8, 0);
        FX_TEST(4f18b0, 0);
        FX_TEST(4f18b4, 0);
        FX_TEST(4f18c0, 0);
        FX_TEST(4fc8cc, 0);
        FX_TEST(3438bc, 0);
        FX_TEST(3438c0, 0);
        FX_TEST(3452c8, 0);
        FX_TEST(4e37c8, 32);
        FX_TEST(4e7140, 32);
        FX_TEST(4e7148, 32);
        FX_TEST(4e7150, 32);
        FX_TEST(4e7158, 32);
        FX_TEST(4e7164, 32);
        FX_TEST(4e7170, 32);
        FX_TEST(4f18b8, 32);
        FX_TEST(3464dc, 32);
        FX_TEST(347318, 64);
        FX_TEST(4f9b3c, 0);
        FX_TEST(4fc300, 0);
        FX_TEST(3438b0, 0);
        FX_TEST(346da8, 32);
        FX_TEST(346df8, 32);
        FX_TEST(346e28, 32);
        FX_TEST(346e80, 32);
        fx.s[0] = fx_anyf(-2, 2);
        FX_ARGS(this_, fx_rnd(5), a_, b_);
        FX_TEST(4f73b4, -32);
    }
    GOT_(0x7f9210) = keep_screen;
    M32(step) = keep_step, M32(law) = keep_law;
    rt_log("porttest: 3000 rounds of the vehicle and pad ports done, %d failures\n", fx.failures - failures);
}
