/* Port tests for CStreaming (engine/src/streaming.rs): the original and the port run on the same random streaming
 * records and lists, with the callees replaced by recorders. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define VAR(slot) GOT_(slot)
#define W(n) ((uint32_t)c->x[n])
#define COUNT_OF(a) ((int)(sizeof(a) / sizeof *(a)))

FAKE(5253fc, fx_note(W(0));)                                 /* CdStreamSync */
FAKE(4a9ad0, fx_note(W(0));)                                 /* ProcessLoadingChannel */
FAKE(4af0e8, fx_note(W(0));)                                 /* RequestModelStream */
FAKE(4abb78, fx_note(W(0)); c->x[0] = fx_next() % 2;)        /* AreAnimsUsedByRequestedModels */
FAKE(2ebb5c, fx_note(W(0));)                                 /* CAnimManager::RemoveAnimBlock */
FAKE(4abda8, )                                               /* RemoveLoadedVehicle */
FAKE(4ab5e4, fx_note(W(0));)                                 /* RemoveBigBuildings */
FAKE(4ab6d8, fx_note(W(0));)                                 /* RemoveIslandsNotUsed */
FAKE(4aafe4, fx_note(W(0));)                                 /* RemoveBuildings */
FAKE(4af920, fx_note(W(0)); fx_note(c->x[1]); fx_note(W(2));) /* RequestSpecialModel */
FAKE(3a1420, fx_note(W(1)); fx_note(W(2)); c->x[0] = fx_next() % 4 == 0;) /* cWorldStream::pDynamic */

#define NUM_INFOS 320
static uint8_t stream[0x30500], infos[NUM_INFOS][0x60], world_stream[0x20], channels[0x50], do_load[0x40];
static uint8_t tex_entries[4 * 0x20], tex_flags[4], col_entries[16 * 0x38], col_flags[16], buffer[300];
static uint64_t stream_ptr, world_ptr, info_ptrs[NUM_INFOS], tex_pool[4], col_pool[4], vtable[16];
static int32_t num_infos, requested, priority, channel_error, last_deleted;
static uint32_t size_out;
static uint8_t chunk_files, resource_models;

/* the streaming ids the cases use: models, texture lists, collision files, animation blocks */
static const uint16_t ids[] = {1, 5, 7, 9, 0x6d, 0x6e, 0x9d, 0x106, 0x111, 0x124, 300, 301,
                               0x1325, 0x1326, 0x1327, 0x17d5, 0x17d6, 0x17e3, 0x17e4};

static void info_remove(CPU *c) { fx_note(0x18); fx_note(c->x[0]); }
static void info_anim(CPU *c) {
    fx_note(0x48);
    fx_note(c->x[0]);
    c->x[0] = fx_next() % 3 ? fx_next() % 2 : 0xffffffffu;
}

static void link_node(uint64_t head, uint64_t node) {
    uint64_t first = M64(head);
    M64(node) = first, M64(node + 8) = head, M64(head) = node, M64(first + 8) = node;
}

static void fill(void) {
    uint64_t s = AT(stream);
    memset(stream, 0, sizeof stream);
    for (int k = 0; k < 2; k++) {
        uint64_t head = s + (k ? 0x304b8 : 0x30478), tail = s + (k ? 0x304d8 : 0x30498);
        M64(head) = tail, M64(tail + 8) = head;
    }
    M32(s) = (uint32_t)rand() << 8;
    for (int i = 0; i < COUNT_OF(ids); i++) {
        uint64_t e = s + ids[i] * 0x20;
        unsigned state = fx_rnd(4);
        M8(e + 0x18) = state;
        M8(e + 0x19) = fx_rnd(3) == 0 ? 0 : (uint8_t)(rand() & (fx_rnd(4) == 0 ? 0xff : 0x9f));
        M32(e + 0x20) = fx_rnd(3) == 0 ? 0 : fx_rnd(2000);
        if ((state == 1 || state == 2) && fx_rnd(4) != 0) link_node(s + (state == 2 ? 0x304b8 : 0x30478), e + 8);
    }
    for (int i = 0; i < NUM_INFOS; i++) {
        uint64_t info = AT(infos[i]);
        M64(info) = AT(vtable);
        M8(info + 0x28) = fx_rnd(9);
        M16(info + 0x3c) = (uint16_t)(int16_t)((int)fx_rnd(4) - 1);
        M16(info + 0x3e) = 1 + fx_rnd(3); /* slot 0 of a store is never used */
        M8(info + 0x55) = 0;
        info_ptrs[i] = info;
    }
    num_infos = NUM_INFOS;
    M64(AT(world_stream) + 0x18) = fx_rnd(2);
    requested = fx_rnd(50), priority = fx_rnd(20);
    fx_noise(AT(channels), sizeof channels);
    for (int k = 0; k < 2; k++) {
        M32(AT(channels) + 0x28 * k) = fx_rnd(2) ? ids[fx_rnd(COUNT_OF(ids))] : 0xffffffffu;
        M32(AT(channels) + 0x28 * k + 0x10) = fx_rnd(3);
    }
    channel_error = fx_rnd(2) ? -1 : (int)fx_rnd(3);
    M8(AT(do_load) + 0x3d) = fx_rnd(3) != 0;
    chunk_files = fx_rnd(2), resource_models = fx_rnd(2);
    last_deleted = fx_rnd(100);
    memset(tex_entries, 0, sizeof tex_entries), memset(tex_flags, 1, sizeof tex_flags);
    memset(col_entries, 0, sizeof col_entries), memset(col_flags, 1, sizeof col_flags);
    for (int i = 0; i < 16; i++) M8(AT(col_entries) + i * 0x38 + 4) = 1;
    fx_noise(AT(buffer), sizeof buffer);
    for (int i = 0; i < 300; i += 3) buffer[i] = 0xff;
}

static void watch(void) {
    fx_reset_ranges();
    fx_watch(AT(stream), sizeof stream);
    fx_watch(AT(infos), sizeof infos);
    fx_watch(AT(channels), sizeof channels);
    fx_watch(AT(&requested), 4), fx_watch(AT(&priority), 4), fx_watch(AT(&last_deleted), 4);
    fx_watch(AT(tex_entries), sizeof tex_entries);
    fx_watch(AT(col_entries), sizeof col_entries);
    fx_watch(AT(buffer), sizeof buffer);
    fx_watch(AT(&size_out), 4);
}

void porttest_stream(CPU *c) {
    static const uint32_t slots[] = {0x7f9060, 0x7f9000, 0x7f9a30, 0x7f8fa0, 0x7f8fb0, 0x7fa2f8, 0x7fc5e8, 0x7fc5d0,
                                     0x7fc5c0, 0x7fc5f8, 0x7fa928, 0x7fc600, 0x7f99d8, 0x7f9988};
    uint64_t values[COUNT_OF(slots)], old[COUNT_OF(slots)];
    static uint64_t info_table;
    stream_ptr = AT(stream), world_ptr = AT(world_stream), info_table = AT(info_ptrs);
    tex_pool[0] = AT(tex_entries), tex_pool[1] = AT(tex_flags), tex_pool[2] = 4;
    col_pool[0] = AT(col_entries), col_pool[1] = AT(col_flags), col_pool[2] = 16;
    static uint64_t tex_pool_ptr, col_pool_ptr;
    tex_pool_ptr = AT(tex_pool), col_pool_ptr = AT(col_pool);
    values[0] = AT(&stream_ptr), values[1] = AT(&chunk_files), values[2] = AT(&world_ptr), values[3] = AT(&num_infos);
    values[4] = AT(&info_table), values[5] = AT(&requested), values[6] = AT(&priority), values[7] = AT(channels);
    values[8] = AT(&channel_error), values[9] = AT(do_load), values[10] = AT(&resource_models);
    values[11] = AT(&last_deleted), values[12] = AT(&tex_pool_ptr), values[13] = AT(&col_pool_ptr);
    for (int i = 0; i < COUNT_OF(slots); i++) old[i] = VAR(slots[i]), VAR(slots[i]) = values[i];
    vtable[3] = rt_thunk(info_remove, "stream_info_remove");
    vtable[9] = rt_thunk(info_anim, "stream_info_anim");
    int before = fx.failures;

#define RUN(addr, bits, a0, a1, a2) \
    do { fill(); watch(); porttest_real = 0x##addr; FX_ARGS(a0, a1, a2, 0); FX_TEST(addr, bits); } while (0)
#define ID ids[fx_rnd(COUNT_OF(ids))]
#define MODEL ids[fx_rnd(12)]
#define RELEASABLE ids[fx_rnd(15)] /* models and texture lists: the game releases nothing else */
    for (int it = 0; it < 1500; it++) {
        unsigned flags = rand() & 0x1f;
        RUN(4a981c, 0, ID, 0, 0);
        RUN(4aa318, 0, ID, flags, 0);
        RUN(4ad86c, 0, RELEASABLE, 0, 0);
        RUN(4a6c10, 0, RELEASABLE, 0, 0);
        RUN(4a6ccc, 0, RELEASABLE, 0, 0);
        RUN(4b0164, 0, fx_rnd(2), 0, 0);
        RUN(4b022c, 0, fx_rnd(2), 0, 0);
        RUN(4b02f0, 0, fx_rnd(2), 0, 0);
        RUN(4ad92c, 0, MODEL, 0, 0);
        RUN(4b0134, 0, fx_rnd(4), AT(buffer), flags);
        RUN(4b013c, 32, fx_rnd(2), 0, 0);
        RUN(4aa858, 32, ID, 0, 0);
        RUN(4b09c4, 0, 0, 0, 0);
        RUN(4b03fc, 0, AT(buffer), AT(&size_out), 0);
        RUN(4b0450, 0, AT(buffer), fx_rnd(301), 0);
        RUN(4af558, 0, 0, 0, 0);
        RUN(4a695c, 0, 0, 0, 0);
        RUN(4a97ac, 0, 0, 0, 0);
        RUN(4aa980, 0, fx_rnd(6), 0, 0);
        RUN(4aa9f8, 0, fx_rnd(6), 0, 0);
        RUN(4b03b4, 0, 0, 0, 0);
        RUN(4afcd8, 0, 0, 0, 0);
        RUN(4afd20, 0, 0, 0, 0);
        if (it % 8 == 0) { /* these two walk thousands of ids */
            RUN(4a6d88, 0, 0, 0, 0);
            RUN(4abd04, 0, 0, 0, 0);
        }
    }
    porttest_real = 0;
    for (int i = 0; i < COUNT_OF(slots); i++) VAR(slots[i]) = old[i];
    rt_log("porttest: streaming done, %d mismatches\n", fx.failures - before);
}
