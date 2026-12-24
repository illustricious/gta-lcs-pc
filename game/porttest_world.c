/* CStreaming: throwing out buildings and objects, and loading what is around a position (LCS_PORT_TEST=1). */
#include "porttest_fx.h"

#define AT(p) ((uint64_t)(uintptr_t)(p))
#define VAR(slot) M64(G_BASE + (slot))
#define COUNT_OF(a) (int)(sizeof(a) / sizeof(a[0]))
#define W(n) ((uint32_t)c->x[n])

FAKE(331bf0, fx_note(c->x[0]); c->x[0] = fx_next() & 1;) /* CEntity::IsVisible */

#define NUM_INFOS 320
#define NUM_ENTITIES 64
static uint8_t stream[0x30540], infos[NUM_INFOS][0x80], sectors[100 * 100 * 0x58], world_stream[0x20];
static uint8_t entities[NUM_ENTITIES][0x200], pool_entities[4][8 * 0x270], pool_marks[4][8];
static uint8_t camera[0x100], players[2 * 0x1a0], player_ped[0x600], focus, hours, disabled;
static uint64_t nodes[512][3], pools[4][3], pool_ptrs[4], info_ptrs[NUM_INFOS], info_table, vtable[16];
static uint64_t stream_ptr, world_ptr, sector_ptr, list_head;
static int32_t num_infos;
static uint16_t scan_code;
static float position[2];
static int nnodes;

static void entity_instance(CPU *c) { fx_note(0x38); fx_note(c->x[0]); }
static void entity_delete(CPU *c) { fx_note(0x40); fx_note(c->x[0]); }

static unsigned some_id(void) { return fx_rnd(4) == 0 ? fx_rnd(8) : fx_rnd(NUM_INFOS - 20); } /* below num_infos */

static void fill_entity(uint64_t e) {
    static const uint64_t bits[] = {0x800000, 0x1000000, 1ull << 31, 1ull << 34, 1ull << 43, 0x80000, 1ull << 19,
                                    1ull << 28, 1ull << 36, 1ull << 45};
    uint64_t flags = 0;
    for (int i = 0; i < COUNT_OF(bits); i++)
        if (fx_rnd(i == 0 || i == 5 ? 2 : 6) == 0) flags |= bits[i];
    M64(e) = AT(vtable);
    MF32(e + 0x40) = fx_rnd(3) == 0 ? position[0] + fx_anyf(-150, 150) : fx_anyf(-2100, 2100);
    MF32(e + 0x44) = fx_rnd(3) == 0 ? position[1] + fx_anyf(-150, 150) : fx_anyf(-2100, 2100);
    M64(e + 0x58) = flags;
    M64(e + 0x70) = fx_rnd(3) == 0 ? 0 : AT(player_ped);
    M16(e + 0x78) = fx_rnd(3) == 0 ? scan_code : (uint16_t)rand();
    M16(e + 0x7c) = some_id();
    M8(e + 0x7e) = fx_rnd(5);
    M8(e + 0x7f) = fx_rnd(3) == 0 ? 13 : fx_rnd(5);
    M8(e + 0x1f4) = fx_rnd(3);
}

/* a list of up to `most` entities, linked through nodes {entity, -, next} */
static uint64_t make_list(int most) {
    uint64_t head = 0;
    for (int n = fx_rnd(most + 1); n > 0 && nnodes < COUNT_OF(nodes); n--, nnodes++) {
        nodes[nnodes][0] = AT(entities[fx_rnd(NUM_ENTITIES)]);
        nodes[nnodes][2] = head;
        head = AT(nodes[nnodes]);
    }
    return head;
}

static void fill(void) {
    uint64_t s = AT(stream);
    position[0] = fx_anyf(-2100, 2100), position[1] = fx_anyf(-2100, 2100);
    scan_code = rand();
    nnodes = 0;
    list_head = make_list(12);
    for (int i = 0; i < NUM_ENTITIES; i++) fill_entity(AT(entities[i]));
    /* sector lists: everywhere a few, more of them around the position */
    memset(sectors, 0, sizeof sectors);
    static const int lists[] = {0, 8, 0x18, 0x20, 0x48, 0x50};
    int px = (int)(position[0] / 40.0f + 50.0f), py = (int)(position[1] / 40.0f + 50.0f);
    for (int i = 0; i < 80; i++) {
        int x = i < 40 ? px - 6 + (int)fx_rnd(13) : (int)fx_rnd(100), y = i < 40 ? py - 6 + (int)fx_rnd(13) : (int)fx_rnd(100);
        if (x < 0 || x > 99 || y < 0 || y > 99) continue;
        M64(AT(sectors) + (y * 100 + x) * 0x58 + lists[fx_rnd(6)]) = make_list(3);
    }
    for (int p = 0; p < 4; p++) {
        int size = p == 2 ? 0x270 : 0x90;
        pools[p][0] = AT(pool_entities[p]), pools[p][1] = AT(pool_marks[p]), pools[p][2] = fx_rnd(9);
        pool_ptrs[p] = AT(pools[p]);
        for (int i = 0; i < 8; i++) {
            pool_marks[p][i] = fx_rnd(4) == 0 ? 0x80 : 1;
            fill_entity(AT(pool_entities[p]) + i * size);
        }
    }
    for (int i = 0; i < NUM_INFOS; i++) {
        uint64_t info = AT(infos[i]);
        M8(info + 0x28) = fx_rnd(9);
        M16(info + 0x3c) = fx_rnd(3) == 0;
        M16(info + 0x56) = fx_rnd(16);
        M8(info + 0x54) = 1 + fx_rnd(3);
        for (int k = 0; k < 3; k++) MF32(info + 0x48 + 4 * k) = fx_anyf(0, 200);
        M32(info + 0x60) = fx_rnd(24), M32(info + 0x64) = fx_rnd(24);
        info_ptrs[i] = info;
    }
    /* RemoveIslandsNotUsed: the island ids and, sometimes, the buildings already found */
    memset(stream, 0, sizeof stream);
    for (int k = 0; k < 2; k++) {
        uint64_t head = s + (k ? 0x304b8 : 0x30478), tail = s + (k ? 0x304d8 : 0x30498);
        M64(head) = tail, M64(tail + 8) = head;
    }
    for (int k = 0; k < 5; k++) {
        M32(s + 0x304f8 + 4 * k) = M16(AT(pool_entities[0]) + fx_rnd(8) * 0x90 + 0x7c);
        M64(s + 0x30510 + 8 * k) = fx_rnd(3) == 0 ? AT(entities[fx_rnd(NUM_ENTITIES)]) : 0;
    }
    if (fx_rnd(2)) M64(s + 0x30510) = 0;
    for (int i = 0; i < NUM_INFOS; i++) {
        uint64_t e = s + i * 0x20;
        unsigned state = fx_rnd(4);
        M8(e + 0x18) = state;
        M8(e + 0x19) = fx_rnd(3) == 0 ? 0 : (uint8_t)rand();
        if (fx_rnd(3) == 0) M64(e + 8) = AT(player_ped); /* on some list */
        else if (state == 1 && fx_rnd(2)) M64(e + 8) = 0;
    }
    num_infos = fx_rnd(4) == 0 ? NUM_INFOS - 20 : NUM_INFOS;
    M64(AT(world_stream) + 0x18) = fx_rnd(2);
    focus = fx_rnd(2);
    M64(AT(players) + 0x1a0 * focus) = AT(player_ped);
    M64(AT(player_ped) + 0x5f0) = AT(entities[fx_rnd(NUM_ENTITIES)]);
    hours = fx_rnd(24);
    disabled = 1;
    MF32(AT(camera) + 0xf0) = fx_anyf(0.5f, 2.0f);
}

static void watch(void) {
    fx_reset_ranges();
    fx_watch(AT(stream), sizeof stream);
    fx_watch(AT(entities), sizeof entities);
    fx_watch(AT(pool_entities), sizeof pool_entities);
    fx_watch(AT(&disabled), 1);
}

void porttest_world(CPU *c) {
    static const uint32_t slots[] = {0x7f9060, 0x7f9a30, 0x7f8fa0, 0x7f8fb0, 0x7f9838, 0x7f9e10, 0x7f9ee8, 0x7f9ef0,
                                     0x7f9a40, 0x7f9830, 0x7f9178, 0x7f9770, 0x7f9190, 0x7f9118, 0x7f9120};
    uint64_t values[COUNT_OF(slots)], old[COUNT_OF(slots)];
    stream_ptr = AT(stream), world_ptr = AT(world_stream), sector_ptr = AT(sectors), info_table = AT(info_ptrs);
    values[0] = AT(&stream_ptr), values[1] = AT(&world_ptr), values[2] = AT(&num_infos), values[3] = AT(&info_table);
    values[4] = AT(&sector_ptr), values[5] = AT(&scan_code);
    for (int p = 0; p < 4; p++) values[6 + p] = AT(&pool_ptrs[p]);
    values[10] = AT(&disabled), values[11] = AT(&hours), values[12] = AT(camera);
    values[13] = AT(&focus), values[14] = AT(players);
    for (int i = 0; i < COUNT_OF(slots); i++) old[i] = VAR(slots[i]), VAR(slots[i]) = values[i];
    vtable[7] = rt_thunk(entity_instance, "world_entity_instance");
    vtable[8] = rt_thunk(entity_delete, "world_entity_delete");
    int before = fx.failures;

#define RUN(addr, bits, a0, a1, a2) \
    do { fill(); watch(); porttest_real = 0x##addr; FX_ARGS(a0, a1, a2, 0); FX_TEST(addr, bits); } while (0)
#define COORD (int)(position[fx_rnd(2)] / 40.0f + 50.0f) - 3 + (int)fx_rnd(7)
    for (int it = 0; it < 1500; it++) {
        RUN(4ab5e4, 0, fx_rnd(5), 0, 0);
        RUN(4aafe4, 0, fx_rnd(5), 0, 0);
        RUN(4ab328, 0, fx_rnd(3) == 0 ? 13 : fx_rnd(5), 0, 0);
        RUN(4ab6d8, 0, fx_rnd(5), 0, 0);
        RUN(4a7d10, 0, AT(&list_head), COORD, COORD);
        RUN(4ad3b0, 32, AT(&list_head), fx_rnd(2), 0);
        RUN(4ad5ac, 32, AT(&list_head), fx_rnd(2), 0);
        RUN(4aa76c, 0, AT(&list_head), 0, 0);
        RUN(4aa0d8, 0, AT(&list_head), rand() & 0x1f, 0);
        /* the rectangle is around the position, sometimes with an entity on its edge */
        fill();
        watch();
        porttest_real = 0x4aa1b0;
        for (int i = 0; i < 6; i++) fx.s[i] = position[i & 1] + (i < 2 ? 0 : (i < 4 ? -1 : 1) * fx_anyf(0, 200));
        if (list_head && fx_rnd(3) == 0) fx.s[fx_rnd(2) ? 2 : 4] = MF32(M64(list_head) + 0x40);
        if (list_head && fx_rnd(3) == 0) fx.s[fx_rnd(2) ? 3 : 5] = MF32(M64(list_head) + 0x44);
        FX_ARGS(AT(&list_head), rand() & 0x1f, 0, 0);
        FX_TEST(4aa1b0, 0);
        RUN(4aa624, 0, AT(position), 0, 0);
        if (it % 16 == 0) { /* these walk the whole world or every model */
            RUN(4a6a20, 0, 0, 0, 0);
            RUN(4a7df8, 0, AT(position), 0, 0);
            RUN(4a67a0, 0, 0, 0, 0);
        }
    }
    porttest_real = 0;
    for (int i = 0; i < COUNT_OF(slots); i++) VAR(slots[i]) = old[i];
    rt_log("porttest: world streaming done, %d mismatches\n", fx.failures - before);
}
