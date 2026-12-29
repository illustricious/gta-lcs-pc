/* Port tests for CPed's state, aim, look and animation flag functions (engine/src/pedstate.rs). */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))

static uint8_t ped[0x1000], assoc[4][0x40], group[0x40], link[3][0x40], entity[2][0x100], info[0x100], players[2 * 0x298 + 0x200];
static uint64_t head, pool_ptr, pool_record[4];
static uint32_t assoc_count;

static uint64_t next_assoc(uint64_t at) {
    uint32_t i = at ? (uint32_t)((at - AT(assoc)) / sizeof assoc[0]) + 1 : 0;
    return i < assoc_count ? AT(assoc[i]) : 0;
}

FAKE(2ea3c8, fx_note(c->x[0]); c->x[0] = next_assoc(0);) /* GET_FIRST */
FAKE(2efb18, fx_note(c->x[0]); c->x[0] = next_assoc(c->x[0]);) /* GET_NEXT */
FAKE(2efae8, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = next_assoc(0);) /* GET_FIRST_FLAGGED */
FAKE(2efb20, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); c->x[0] = next_assoc(c->x[0]);) /* GET_NEXT_FLAGGED */
FAKE(457cd0, fx_note(c->x[0]); c->x[0] = fx_next() & 1;) /* RESTORE_LOOK */
FAKE(458b98, fx_note(c->x[0]); c->x[0] = fx_next() & 1;) /* RESTORE_GUN */
FAKE(2ea770, fx_note(c->x[0]); fx_note((uint32_t)c->x[1]); fx_note((uint32_t)c->x[2]);) /* ADD_ANIMATION */
FAKE(41b42c, fx_note(c->x[0]);) /* RESTORE_STATE */
FAKE(332b60, fx_note(c->x[0]); c->x[0] = fx_next() & 1;) /* ENTITY_VALID */
FAKE(446f10, fx_note(c->x[0]);) /* LINE_UP */

static int on;
int porttest_pedstate_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    if (addr == 0x354150) { fx_note(addr); c->x[0] = AT(ped); return 1; }
    if (addr == 0x51594c) { fx_note(addr); fx_note((uint32_t)c->x[0]); c->x[0] = AT(info); return 1; }
    if (addr == 0x41b988) { fx_note(addr); fx_note(c->x[0]); return 1; }
    if (addr == 0x2e0ae8) { fx_note(addr); c->x[0] = fx_next(); return 1; }
    return 0;
}

void porttest_pedstate(CPU *c) {
    extern int porttest_area_active, porttest_ped_active;
    uint64_t time = GOT_(0x7f9208);
    uint32_t keep_time = M32(time);
    uint64_t keep_pool = GOT_(0x7f9a38), keep_players = GOT_(0x7f9190);
    GOT_(0x7f9a38) = AT(&pool_ptr), GOT_(0x7f9190) = AT(players);
    pool_ptr = AT(pool_record);
    on = porttest_area_active = porttest_ped_active = 1;
    int failures = fx.failures;
    for (int it = 0; it < 3000; it++) {
        fx_noise(AT(ped), sizeof ped);
        fx_noise(AT(assoc), sizeof assoc);
        assoc_count = fx_rnd(5);
        M32(AT(ped) + 0x3dc) = fx_rnd(3) == 0 ? 0xb : fx_rnd(2) ? 0x29 : fx_rnd(60);
        M8(AT(ped) + 0x7cc) = fx_rnd(10);
        M32(AT(ped) + 0x6a8 + 0x1c * M8(AT(ped) + 0x7cc)) = fx_rnd(2) ? 0x17 : fx_rnd(40);
        if (fx_rnd(2)) M32(AT(ped) + 0x650) = 0;
        if (fx_rnd(2)) M32(AT(ped) + 0x5ac) = 0;
        static const int slots[] = { 0x448, 0x800, 0x608, 0x7d0, 0x2b0, 0x2c8, 0x118 };
        for (int i = 0; i < 7; i++) M64(AT(ped) + slots[i]) = fx_rnd(3) ? AT(entity[fx_rnd(2)]) : 0;
        M64(AT(ped) + 0x70) = AT(group);
        M64(AT(group) + 0x30) = AT(&head);
        uint32_t links = fx_rnd(4);
        head = links ? AT(link[0]) : 0;
        for (uint32_t i = 0; i < 3; i++) M64(AT(link[i])) = i + 1 < links ? AT(link[i + 1]) : 0;
        M32(time) = rand();
        M32(AT(ped) + 0x824) = rand();
        M64(AT(info) + 0x64) = rand();
        fx_noise(AT(players), sizeof players);
        players[0x8f] = fx_rnd(2);
        for (int i = 0; i < 2; i++)
            if (fx_rnd(2)) players[i * 0x298 + 0x1b8] = 0;
        for (int i = 0; i < 2; i++)
            if (fx_rnd(2)) players[i * 0x298 + 0x1b9] = 0;
        /* a pool in which the ped is at a small index */
        uint32_t index = fx_rnd(48);
        pool_record[0] = AT(ped) - (uint64_t)index * 0xdc0; /* 0x586fb587 is the inverse of 0xdc0 / 64 */
        M32(AT(pool_record) + 0x10) = fx_rnd(48);

        fx_reset_ranges();
        fx_watch(AT(ped), sizeof ped);
        fx_watch(AT(assoc), sizeof assoc);
        fx_watch(AT(link), sizeof link);
        memset(fx.s, 0, sizeof fx.s);
        fx.s[0] = fx_anyf(-3, 3);

        static uint32_t position[4];
        for (int i = 0; i < 3; i++) position[i] = rand() << 16 ^ rand();
        FX_ARGS(ped, fx_rnd(3) ? fx_rnd(60) : 0xb, 0, 0);
        FX_TEST(3e4028, 0);
        FX_TEST(414484, 0);
        FX_TEST(4144d4, 0);
        FX_TEST(41b300, 0);
        FX_TEST(41b338, 0);
        FX_TEST(41cb20, 0);
        FX_TEST(41cb54, 0);
        FX_TEST(41ce4c, 0);
        FX_TEST(42e2c4, 0);
        FX_TEST(41c388, 0);
        FX_TEST(447180, 0);
        FX_TEST(4474a8, 0);
        FX_TEST(44281c, 0);
        FX_TEST(41ac58, 32);
        FX_TEST(5144f8, 32);
        FX_ARGS(ped, rand(), 0, 0);
        FX_TEST(42e934, 0);
        FX_ARGS(ped, fx_rnd(3) ? AT(entity[0]) : 0, 0, 0);
        FX_TEST(41cbcc, 0);
        FX_TEST(42aa3c, 0);
        FX_ARGS(ped, position, 0, 0);
        FX_TEST(4324e8, 0);
        FX_ARGS(fx_rnd(3) ? AT(assoc[0]) : 0, ped, 0, 0);
        FX_TEST(43468c, 0);
        FX_TEST(42b410, 0);
    }
    on = porttest_area_active = porttest_ped_active = 0;
    GOT_(0x7f9a38) = keep_pool, GOT_(0x7f9190) = keep_players;
    M32(time) = keep_time;
    rt_log("porttest: 3000 rounds of the ped state ports done, %d failures\n", fx.failures - failures);
}
