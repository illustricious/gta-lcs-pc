/* Port tests for engine/src/misc_8.rs. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define F32(p) (*(float *)(p))
#define U32(p) (*(uint32_t *)(p))
#define U64(p) (*(uint64_t *)(p))
#define NSLOT 13

static uint8_t pool[0x20], flags[16], entries[16 * 0x7b0], checks[0x260], big[0x800], brief[0x200], object[0x100],
    kids[4][0xb0], matrix[0x40], other[0x40], camera[16], sorted[0x80], links[6][0x20];
static uint16_t text[64], out[64];
static uint64_t pool_ptr, camera_ptr;
static uint32_t now;
static float step;

static float coord(void) { return fx_anyf(-2.0f, 2.0f); }

void porttest_misc_8(CPU *c) {
    static const uint32_t slots[NSLOT] = { 0x7f9ee0, 0x7f9960, 0x7f9ee8, 0x7f9ef0, 0x7f9830, 0x7fb3d0, 0x7fb3d8,
                                           0x7f9720, 0x7f9208, 0x7f91e8, 0x7fca28, 0x7fa2c0, 0 };
    uint64_t keep[NSLOT];
    for (int i = 0; slots[i]; i++) keep[i] = GOT_(slots[i]);
    for (int i = 0; i < 5; i++) GOT_(slots[i]) = AT(&pool_ptr);
    GOT_(0x7f9720) = AT(&pool_ptr), pool_ptr = AT(pool);
    GOT_(0x7fb3d0) = AT(big), GOT_(0x7fb3d8) = AT(brief);
    GOT_(0x7f9208) = AT(&now), GOT_(0x7f91e8) = AT(&step);
    GOT_(0x7fca28) = AT(&camera_ptr), camera_ptr = AT(camera);
    GOT_(0x7fa2c0) = AT(sorted);
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        /* pools: full ones now and then */
        fx_noise(AT(entries), sizeof entries);
        int size = 1 + fx_rnd(8), full = !fx_rnd(5);
        U64(pool) = AT(entries), U64(pool + 8) = AT(flags), U32(pool + 0x10) = size, U32(pool + 0x14) = fx_rnd(size + 1) - 1;
        for (int i = 0; i < 16; i++) flags[i] = (full || fx_rnd(2) ? 0 : 0x80) | fx_rnd(128);
        fx_reset_ranges();
        fx_watch(AT(pool), sizeof pool);
        fx_watch(AT(flags), sizeof flags);
        fx_watch(AT(entries), 16 * 0x90);
        /* a failed search leaves the slot number at `size`: set it again for each pool */
#define FRESH (U32(pool + 0x14) = fx_rnd(size + 1) - 1)
        FRESH; FX_TEST(357104, 64);
        FRESH; FX_TEST(333130, 64);
        FRESH; FX_TEST(3a5f18, 64);
        FRESH; FX_TEST(3a6364, 64);
        FRESH; FX_TEST(32f7b8, 64);
        FRESH;
        int k = fx_rnd(size);
        FX_ARGS(AT(entries) + k * 0x18, 0, 0, 0);
        FX_TEST(35719c, 0);
        FX_ARGS(AT(entries) + k * 0x28, 0, 0, 0);
        FX_TEST(3331cc, 0);
        FX_ARGS(AT(entries) + k * 0x90, 0, 0, 0);
        FX_TEST(3a5ec8, 0);
        FX_TEST(3a6314, 0);
        FX_TEST(32f768, 0);

        /* messages */
        fx_noise(AT(big), sizeof big);
        fx_noise(AT(brief), sizeof brief);
        for (int i = 0; i < 64; i++) text[i] = fx_rnd(4) ? 1 + fx_rnd(200) : '~';
        for (int i = 0; i < 62; i++)
            if (text[i] == '~' && fx_rnd(4)) text[i + 1] = 0x4a + fx_rnd(18);
        /* a "~X~" near the end skips past the terminator: keep zeros after it */
        for (int i = fx_rnd(48); i < 64; i++) text[i] = 0;
        fx_noise(AT(out), sizeof out);
        fx_reset_ranges();
        fx_watch(AT(big), sizeof big);
        fx_watch(AT(brief), sizeof brief);
        fx_watch(AT(out), sizeof out);
        FX_ARGS(fx_rnd(10) ? AT(text) : 0, AT(out), 0, 0);
        FX_TEST(4c009c, 0);
        FX_TEST(4bf984, 0);
        FX_TEST(4bfb24, 0);

        /* stuck and upside-down cars */
        fx_noise(AT(checks), sizeof checks);
        U32(pool + 0x10) = 8;
        for (int i = 0; i < 8; i++) {
            uint8_t *v = entries + i * 0x7b0;
            for (int j = 0; j < 3; j++) F32(v + 0x40 + 4 * j) = coord();
            F32(v + 0x38) = fx_rnd(3) ? -1.0f : fx_anyf(-1.0f, 1.0f);
            for (int j = 0; j < 3; j++) {
                F32(v + 0x90 + 4 * j) = fx_rnd(3) ? 0.0f : fx_anyf(-0.02f, 0.02f);
                F32(v + 0xa0 + 4 * j) = fx_rnd(3) ? 0.0f : fx_anyf(-0.04f, 0.04f);
            }
            flags[i] = fx_rnd(4);
        }
        now = fx_rnd(1000), step = fx_anyf(0.0f, 5.0f);
        for (int i = 0; i < 16; i++) {
            uint8_t *e = checks + i * 0x24;
            U32(e) = fx_rnd(8) ? fx_rnd(8) << 8 | fx_rnd(4) : (uint32_t)-1;
            for (int j = 0; j < 3; j++) F32(e + 4 + 4 * j) = coord();
            U32(e + 0x14) = fx_rnd(600), U32(e + 0x1c) = fx_rnd(600), F32(e + 0x18) = fx_anyf(0.0f, 5.0f);
        }
        fx_reset_ranges();
        fx_watch(AT(checks), sizeof checks);
        FX_ARGS(AT(checks), fx_rnd(2) ? U32(checks + 0x24 * fx_rnd(16)) : rand(), 0, 0);
        FX_TEST(3ddacc, 32);
        FX_ARGS(AT(checks), 0, 0, 0);
        FX_TEST(3dd7d0, 0);
        for (int i = 0; i < 6; i++) U32(checks + 8 * i) = fx_rnd(8) ? fx_rnd(8) << 8 | fx_rnd(4) : (uint32_t)-1;
        FX_TEST(3dd47c, 0);

        /* visibility */
        fx_noise(AT(object), sizeof object);
        fx_noise(AT(kids), sizeof kids);
        object[0] = fx_rnd(2) ? 2 : fx_rnd(5);
        int n = fx_rnd(5);
        uint64_t head = AT(object) + 0x10, prev = head;
        for (int i = 0; i < n; i++) U64(prev) = AT(kids[i]), prev = AT(kids[i]);
        U64(prev) = head;
        fx_reset_ranges();
        fx_watch(AT(object), sizeof object);
        fx_watch(AT(kids), sizeof kids);
        uint64_t target = fx_rnd(8) ? AT(object) : 0;
        FX_ARGS(target, rand(), 0, 0);
        FX_TEST(4bdd18, 0);
        FX_ARGS(target, 0, 0, 0);
        FX_TEST(4bd84c, 32);
        for (int i = 0; i < 16; i++) F32(matrix + 4 * i) = coord(), F32(other + 4 * i) = coord();
        for (int i = 0; i < 4; i++) F32(camera + 4 * i) = coord();
        fx_reset_ranges();
        FX_ARGS(AT(matrix), AT(other), fx_rnd(0x800), 0);
        FX_TEST(4bd764, -32);

        /* sorted list: head link at 0, tail at 0x20, free head at 0x40, free tail at 0x60 */
        fx_noise(AT(sorted), sizeof sorted);
        fx_noise(AT(links), sizeof links);
        int used = fx_rnd(4), spare = fx_rnd(3);
        float d = 0.0f;
        prev = AT(sorted);
        for (int i = 0; i < used; i++) {
            d += fx_rnd(3);
            F32(links[i] + 8) = d;
            U64(prev + 0x18) = AT(links[i]), U64(links[i] + 0x10) = prev, prev = AT(links[i]);
        }
        U64(prev + 0x18) = AT(sorted) + 0x20, U64(sorted + 0x20 + 0x10) = prev;
        prev = AT(sorted) + 0x40;
        for (int i = used; i < used + spare; i++)
            U64(prev + 0x18) = AT(links[i]), U64(links[i] + 0x10) = prev, prev = AT(links[i]);
        U64(prev + 0x18) = AT(sorted) + 0x60, U64(sorted + 0x60 + 0x10) = prev;
        fx_reset_ranges();
        fx_watch(AT(sorted), sizeof sorted);
        fx_watch(AT(links), sizeof links);
        fx.s[0] = (float)fx_rnd(8);
        FX_ARGS(rand(), 0, 0, 0);
        FX_TEST(4bdde8, 32);
    }
    for (int i = 0; slots[i]; i++) GOT_(slots[i]) = keep[i];
    rt_log("porttest: 3000 rounds of the misc_8 ports done, %d failures\n", fx.failures - failures);
}
