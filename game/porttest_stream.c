/* Port tests for CStreaming (engine/src/streaming.rs): the original and the port run on the same random streaming
 * records and lists, with the callees replaced by recorders. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define VAR(slot) GOT_(slot)
#define W(n) ((uint32_t)c->x[n])
#define COUNT_OF(a) ((int)(sizeof(a) / sizeof *(a)))

FAKE(5253fc, fx_note(W(0));)                                 /* CdStreamSync */
FAKE(2ebb5c, fx_note(W(0));)                                 /* CAnimManager::RemoveAnimBlock */
FAKE(4ab5e4, fx_note(W(0));)                                 /* RemoveBigBuildings */
FAKE(4ab6d8, fx_note(W(0));)                                 /* RemoveIslandsNotUsed */
FAKE(4aafe4, fx_note(W(0));)                                 /* RemoveBuildings */
FAKE(4af920, fx_note(W(0)); fx_note(c->x[1]); fx_note(W(2));) /* RequestSpecialModel */
FAKE(3b4ccc, fx_note(W(0)); fx_note(W(1));)                  /* CCarCtrl::RemoveFromLoadedVehicleArray */
FAKE(3b4c64, fx_note(W(0)); fx_note(W(1)); fx_note(W(2));)   /* CCarCtrl::AddToLoadedVehicleArray */
FAKE(51f240, fx_note(c->x[0]); fx_note(W(1));)               /* CMemoryHeap::PushMemId */
FAKE(51f244, fx_note(c->x[0]);)                              /* CMemoryHeap::PopMemId */
FAKE(4b04ac, )                                               /* PrintRequestList */
static uint64_t buffers_at(unsigned n);
static uint32_t disc_position(void);
FAKE(525288, fx_note(W(0)); fx_note(c->x[1]); fx_note(W(2)); fx_note(W(3)); c->x[0] = fx_next() % 4 == 0;) /* CdStreamRead */
FAKE(52537c, fx_note(W(0)); static const uint32_t s[] = {0, 0, 0, 0xfa, 0xff, 3}; c->x[0] = s[fx_next() % 6];) /* status */
FAKE(5253f0, c->x[0] = disc_position();)                      /* CdStreamGetLastPosn */
FAKE(2e12b8, fx_note(c->x[0]); fx_note(W(1)); c->x[0] = buffers_at(fx_next());) /* cMemoryManager::Malloc */
FAKE(3452c4, )                                                /* CPad::StopPadsShaking */
FAKE(335d30, fx_note(c->x[0]); fx_note(W(1)); c->x[0] = fx_next() % 4 != 0;) /* CFileLoader::LoadElementFile */
FAKE(335dc8, fx_note(c->x[0]); fx_note(W(1)); c->x[0] = fx_next() % 4 != 0;) /* LoadElementGroupFile */
FAKE(2eae9c, fx_note(c->x[0]); fx_note(W(1)); fx_note(c->x[2]);) /* CAnimManager::LoadAnimFile */
FAKE(2eabe8, )                                                /* CreateAnimAssocGroups */
FAKE(2ebef4, fx_note(W(0)); fx_note(c->x[1]); fx_note(c->x[2]);) /* LoadAnimBlock */
FAKE(381d6c, fx_note(c->x[1]); fx_note(W(2)); fx_note(W(3)); fx_note(W(4)); M64(c->x[0] + 8) = c->x[1] + 0x40;)
FAKE(3a1420, fx_note(W(1)); fx_note(W(2)); c->x[0] = fx_next() % 4 == 0;) /* cWorldStream::pDynamic */

#define NUM_INFOS 320
static uint8_t stream[0x30500], infos[NUM_INFOS][0x60], world_stream[0x20], channels[0x50], do_load[0x40];
static uint8_t tex_entries[0x4b0 * 0x20], tex_flags[0x4b0], col_entries[16 * 0x38], col_flags[16], buffer[300];
static uint8_t anim_blocks[4 * 0x28], entities[3][8 * 0x90], entity_flags[3][8], list_entities[4][0x60];
static uint64_t anim_manager[2], pools[3][4], pool_ptrs[3], nodes[4][3], list_head, ped_groups_ptr, entity_vtable[16];
static uint32_t ped_groups[2 * 16];
static uint64_t stream_ptr, world_ptr, info_ptrs[NUM_INFOS], tex_pool[4], col_pool[4], vtable[16];
static int32_t num_infos, requested, priority, channel_error, last_deleted;
static uint32_t size_out;
static uint8_t chunks[4][0x200], objects[0x100], small_heap[8], cutscene, make_resources;
static int32_t last_image;
static uint64_t buffers_at(unsigned n) { return AT(chunks[n % 4]); }
static uint32_t disc_position(void) { return fx_next() % 5000; }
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

static void info_chunk(CPU *c) { fx_note(0x50); fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]); }
static void info_object(CPU *c) {
    fx_note(0x30);
    fx_note(c->x[0]);
    c->x[0] = AT(objects) + 0x60 * (fx_next() % 4);
}

static void entity_delete(CPU *c) { fx_note(0x40); fx_note(c->x[0]); }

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
    last_deleted = fx_rnd(20);
    memset(tex_entries, 0, sizeof tex_entries), memset(tex_flags, 0x80, sizeof tex_flags);
    for (int i = 0; i < 4; i++) {
        tex_flags[i] = 1; /* GetNumRefs on a free slot crashes, in the game too */
        M64(AT(tex_entries) + i * 0x20) = fx_rnd(4) == 0 ? 0 : AT(buffer);
        M16(AT(tex_entries) + i * 0x20 + 8) = fx_rnd(3) == 0;
    }
    for (int i = 0; i < 4; i++) M16(AT(anim_blocks) + i * 0x28 + 0x16) = fx_rnd(3) == 0;
    /* the ring of loaded vehicles and the ped models of the zone */
    for (int i = 0; i < 20; i++) M32(s + 0x303f8 + 4 * i) = fx_rnd(5) == 0 ? 0xffffffffu : ids[fx_rnd(12)];
    if (fx_rnd(8) == 0)
        for (int i = 0; i < 20; i++) M32(s + 0x303f8 + 4 * i) = ids[fx_rnd(12)];
    for (int i = 0; i < 16; i++) M8(s + 0x30448 + i) = fx_rnd(3) != 0;
    M32(s + 0x30458) = fx_rnd(16), M32(s + 0x3045c) = fx_rnd(8);
    M32(s + 0x30460) = fx_rnd(3) == 0 ? 0xffffffffu : fx_rnd(2);
    for (int i = 0; i < 32; i++) ped_groups[i] = fx_rnd(3) == 0 ? 0xffffffffu : ids[fx_rnd(12)];
    for (int i = 0; i < NUM_INFOS; i++) {
        M8(AT(infos[i]) + 0x69) = fx_rnd(3) == 0 ? 0xff : fx_rnd(4);
        M16(AT(infos[i]) + 0x6c) = rand();
    }
    for (int p = 0; p < 3; p++) {
        pools[p][0] = AT(entities[p]), pools[p][1] = AT(entity_flags[p]), pools[p][2] = fx_rnd(9);
        pool_ptrs[p] = AT(pools[p]);
        for (int i = 0; i < 8; i++) {
            entity_flags[p][i] = fx_rnd(3) == 0 ? 0x80 : 1;
            M16(AT(entities[p]) + i * 0x90 + 0x7c) = ids[fx_rnd(12)];
        }
    }
    /* the disc images, the channels' buffers and chunk headers, and what ConvertBufferToObject reads */
    last_image = fx_rnd(2);
    M32(s + 0x303e8) = fx_rnd(4) == 0 ? 0xffffffffu : fx_rnd(3000), M32(s + 0x303ec) = fx_rnd(3000);
    M32(s + 0x303f0) = fx_rnd(3000);
    for (int i = 0; i < COUNT_OF(ids); i++) M32(s + ids[i] * 0x20 + 0x1c) = fx_rnd(5000);
    M8(s + 0xf8) = fx_rnd(2); /* the player model's state, read for animation blocks */
    if (M8(s + 0xf8) == 0) M8(s + 0xf8) = fx_rnd(4);
    cutscene = fx_rnd(4) == 0, make_resources = fx_rnd(4) == 0;
    M8(G_BASE + 0x9bbfe0) = fx_rnd(10) == 0;
    static const uint32_t magics[] = {0x006d646c, 0x00746578, 0x616e696d, 0x636f6c32};
    for (int k = 0; k < 4; k++) {
        uint64_t b = AT(chunks[k]);
        fx_noise(b, sizeof chunks[k]);
        M32(b) = magics[fx_rnd(4)];
        M32(b + 8) = fx_rnd(0x400), M32(b + 0xc) = 0x40 + fx_rnd(0x1c0), M32(b + 0x10) = 0x100 + 4 * fx_rnd(16);
        M32(b + 0x14) = fx_rnd(8);
        for (int i = 0x20; i < 0x100; i += 4) M32(b + i) = fx_rnd(3) == 0 ? rand() : fx_rnd(0x240);
        for (int i = 0x100; i < 0x180; i += 4) M32(b + i) = fx_rnd(3) == 0 ? fx_rnd(0x20) : 0x20 + 4 * fx_rnd(0x80);
    }
    for (int k = 0; k < 2; k++) {
        M64(AT(channels) + 0x28 * k + 8) = AT(chunks[fx_rnd(4)]);
        M32(AT(channels) + 0x28 * k + 0x18) = fx_rnd(5000), M32(AT(channels) + 0x28 * k + 0x1c) = fx_rnd(50);
    }
    for (int i = 0; i < 4; i++) {
        uint64_t o = AT(objects) + 0x60 * i;
        M8(o) = fx_rnd(4);
        M16(o + 0x50) = fx_rnd(2) ? 0xffff : fx_rnd(100);
        M8(AT(anim_blocks) + i * 0x28 + 0x14) = fx_rnd(3) != 0;
    }
    for (int i = 0; i < NUM_INFOS; i++) M16(AT(infos[i]) + 0x56) = fx_rnd(3) == 0 ? 0x10 : 0;
    list_head = 0;
    for (int i = 0; i < 4; i++) {
        M64(AT(list_entities[i])) = AT(entity_vtable);
        M64(AT(list_entities[i]) + 0x58) = fx_rnd(3) == 0 ? 1ull << (fx_rnd(2) ? 31 : 34) : fx_rnd(2) << 30;
        if (fx_rnd(4) != 0) nodes[i][0] = AT(list_entities[i]), nodes[i][2] = list_head, list_head = AT(nodes[i]);
    }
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
    fx_watch(AT(chunks), sizeof chunks);
    fx_watch(AT(objects), sizeof objects);
    fx_watch(AT(anim_blocks), sizeof anim_blocks);
    fx_watch(AT(&channel_error), 4), fx_watch(AT(&last_image), 4);
    fx_watch(G_BASE + 0x9bbfe0, 1);
}

void porttest_stream(CPU *c) {
    static const uint32_t slots[] = {0x7f9060, 0x7f9000, 0x7f9a30, 0x7f8fa0, 0x7f8fb0, 0x7fa2f8, 0x7fc5e8, 0x7fc5d0,
                                     0x7fc5c0, 0x7fc5f8, 0x7fa928, 0x7fc600, 0x7f99d8, 0x7f9988, 0x7f8fc0,
                                     0x7fa8a8, 0x7f9ee8, 0x7f9ef0, 0x7f9830,
                                     0x7fc5f0, 0x7f8fd8, 0x7f9030, 0x7f9040};
    uint64_t values[COUNT_OF(slots)], old[COUNT_OF(slots)];
    static uint64_t info_table;
    stream_ptr = AT(stream), world_ptr = AT(world_stream), info_table = AT(info_ptrs);
    tex_pool[0] = AT(tex_entries), tex_pool[1] = AT(tex_flags), tex_pool[2] = 0x4b0;
    static uint64_t anim_manager_ptr;
    anim_manager[1] = AT(anim_blocks), anim_manager_ptr = AT(anim_manager), ped_groups_ptr = AT(ped_groups);
    col_pool[0] = AT(col_entries), col_pool[1] = AT(col_flags), col_pool[2] = 16;
    static uint64_t tex_pool_ptr, col_pool_ptr;
    tex_pool_ptr = AT(tex_pool), col_pool_ptr = AT(col_pool);
    values[0] = AT(&stream_ptr), values[1] = AT(&chunk_files), values[2] = AT(&world_ptr), values[3] = AT(&num_infos);
    values[4] = AT(&info_table), values[5] = AT(&requested), values[6] = AT(&priority), values[7] = AT(channels);
    values[8] = AT(&channel_error), values[9] = AT(do_load), values[10] = AT(&resource_models);
    values[11] = AT(&last_deleted), values[12] = AT(&tex_pool_ptr), values[13] = AT(&col_pool_ptr);
    values[14] = AT(&anim_manager_ptr), values[15] = AT(&ped_groups_ptr);
    for (int p = 0; p < 3; p++) values[16 + p] = AT(&pool_ptrs[p]);
    values[19] = AT(&last_image), values[20] = AT(small_heap), values[21] = AT(&cutscene);
    values[22] = AT(&make_resources);
    for (int i = 0; i < COUNT_OF(slots); i++) old[i] = VAR(slots[i]), VAR(slots[i]) = values[i];
    vtable[6] = rt_thunk(info_object, "stream_info_object");
    vtable[10] = rt_thunk(info_chunk, "stream_info_chunk");
    porttest_stream_active = 1;
    entity_vtable[8] = rt_thunk(entity_delete, "stream_entity_delete");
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
            RUN(4ada1c, 32, fx_rnd(2), 0, 0);
        }
        RUN(4abb78, 32, fx_rnd(3) == 0 ? 0xffffffffu : fx_rnd(2), 0, 0);
        RUN(4abf18, 32, fx_rnd(5), 0, 0);
        RUN(4abda8, 32, 0, 0, 0);
        RUN(4ac02c, 32, fx_rnd(3) == 0 ? 0 : rand() & 0x3f, 0, 0);
        porttest_releases = AT(infos[ids[fx_rnd(12)]]) + 0x3c;
        porttest_streaming = AT(stream); /* these walk the loaded list and expect removals to take effect */
        RUN(4aaa70, 0, 0, 0, 0);
        RUN(4ad6a0, 32, fx_rnd(2), 0, 0);
        porttest_streaming = porttest_releases = 0;
        RUN(4ad4a0, 32, 0, 0, 0);
        RUN(4aec0c, 32, 0, 0, 0);
        RUN(4ae9f8, 32, ids[fx_rnd(12)], 0, 0);
        RUN(4aba30, 0, 0, 0, 0);
        RUN(4a7cbc, 0, AT(&list_head), 0, 0);
        RUN(4b0c6c, 0, AT(buffer), 0, 0);
        RUN(4aebf0, 0, 0, 0, 0);
        RUN(4aec00, 0, 0, 0, 0);
        RUN(4b04a8, 0, 0, 0, 0);
        /* reading and converting */
        RUN(4af05c, 32, fx_rnd(3) ? fx_rnd(5000) : M32(AT(stream) + 0x303e8 + 4 * last_image) + (fx_rnd(2) ? M32(AT(stream) + 0x303f0) : 0), 0, 0);
        RUN(4aedb0, 32, fx_rnd(5000), fx_rnd(2), 0);
        porttest_streaming = AT(stream); /* RequestModelStream skips over files that RemoveModel takes away */
        RUN(4af0e8, 0, fx_rnd(2), 0, 0);
        porttest_streaming = 0;
        RUN(4a9ad0, 32, fx_rnd(2), 0, 0);
        RUN(4aacc0, 32, fx_rnd(2), 0, 0);
        RUN(4a8318, 0, fx_rnd(2), 0, 0);
        unsigned chunk = fx_rnd(4), any = ids[fx_rnd(COUNT_OF(ids))];
        RUN(4adbd8, 32, AT(chunks[chunk]), ids[fx_rnd(12)], 0);
        RUN(4ade34, 32, AT(chunks[chunk]), any, fx_rnd(2));
        RUN(4adf38, 32, AT(chunks[chunk]), any, 0);
        RUN(4ae01c, 32, AT(chunks[chunk]), any, 0);
        RUN(4ae100, 32, AT(chunks[chunk]), any, 0);
        RUN(4ae100, 32, AT(chunks[chunk]), ids[fx_rnd(12)], 0);
    }
    porttest_real = 0, porttest_stream_active = 0;
    M8(G_BASE + 0x9bbfe0) = 0;
    for (int i = 0; i < COUNT_OF(slots); i++) VAR(slots[i]) = old[i];
    rt_log("porttest: streaming done, %d mismatches\n", fx.failures - before);
}
