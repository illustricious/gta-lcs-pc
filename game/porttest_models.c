/* Port tests for the model info classes (engine/src/modelinfos.rs, LCS_PORT_TEST=1): fake models, element arrays, IDE
 * data and pools. The game globals the tests point at them are saved first and put back at the end. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define W(n) ((uint32_t)c->x[n])

extern uint8_t fx_objects[0x2000]; /* porttest_model.c: what operator new hands out */

#define NMODELS 8
#define IDE (GOT_(0x7f9980))
#define IDE_BYTES (800 * 0x1a)
#define NODES (GOT_(0x7fc1d8))

static uint8_t models[NMODELS][0x80], cols[NMODELS][0x60], elements[4][0x40], geometry[4][8], frames[4][0x80];
static uint8_t arena[0x2000], instance[0x20], element_copy[0x40], new_node[0x80], tree[16], bones[64 * 0x40];
static uint8_t tex_entries[4 * 0x20], tex_flags[4], anim_blocks[6 * 0x28], nodes[4][16];
static uint64_t ptrs[NMODELS], array[4], vtable[32], tex_pool[4], anim_manager[2], record[2], table[10], name_data[2];
static char names[4][32], text[64];

/* ---- recorders ---------------------------------------------------------------------------------------------------- */

static void note_floats(uint64_t at, int n) { fx_bytes(at, 4 * n); }
static void fill_floats(uint64_t at, int n) {
    for (int i = 0; i < n; i++) MF32(at + 4 * i) = (float)(int)(fx_next() % 2001 - 1000) / 64.0f;
}
/* callees that game/porttest.c also fakes; reached through porttest_game_fake */
static int active;
int porttest_models_fake(uint32_t addr, CPU *c) {
    if (!active || !fx.on) return 0;
    switch (addr) {
    case 0x2d2eb8: fx_note(addr); for (int k = 0; k < 6; k++) fx_note(k < 2 ? c->x[k] : W(k)); return 1;
    case 0x2d2ddc: fx_note(addr); fx_note(c->x[0]); fx_note(c->x[1]); return 1;
    case 0x2e1d20: fx_note(addr); fx_note(W(0)); c->x[0] = AT(arena) + 0x200 * (fx.n & 15); return 1;
    }
    return 0;
}

FAKE(3a68b8, fx_note(c->x[0]);)
FAKE(3a6964, fx_note(c->x[0]);)
FAKE(3a7254, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(W(2) & 1);)
FAKE(2d30f4, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]);)
FAKE(383460, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(38339c, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(3838a0, fx_note(c->x[0]);)
FAKE(3837f8, fx_note(c->x[0]);)
FAKE(4b0c88, fx_note(c->x[0]);)
FAKE(4b0c98, fx_note(c->x[0]);)
FAKE(4b0c5c, fx_note(c->x[0]);)
FAKE(4b0c4c, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4b0c80, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4b0c84, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(2ebd38, fx_note(W(0));)
FAKE(2ea61c, fx_bytes(c->x[0], (int)strlen((const char *)(uintptr_t)c->x[0])); c->x[0] = fx_next() % 5;)
FAKE(2ebff4, fx_note(W(0)); c->x[0] = fx_next() % 32;)
FAKE(4bdc68, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4bd918, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4bdb80, fx_note(c->x[0]); c->x[0] = fx_next() % 4;)
FAKE(4bdb78, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4bb1c4, fx_note(c->x[0]); c->x[0] = AT(names[fx_next() % 4]);)
FAKE(51c5b0, fx_note(c->x[0]);)
FAKE(51c7d4, fx_note(c->x[0]); c->x[0] = AT(element_copy);)
FAKE(51c63c, fx_note(c->x[0]); fx_note(c->x[1]); fx_note(c->x[2]); c->x[0] = fx_next() & 1 ? c->x[0] : 0;)
/* the searches pass {name or id, found}, maybe in a stack frame: log the contents; FillNodeArray passes the array */
FAKE(519bdc, fx_note(c->x[0]); fx_note(c->x[1]);
     if (c->x[1] == GOT_(0x7fba28)) fx_note(c->x[2]);
     else { fx_note(M32(c->x[2])); M64(c->x[2] + 8) = fx_next() & 1 ? AT(nodes[fx_next() & 3]) : 0; })
FAKE(51e22c, fx_note(c->x[0]); c->x[0] = AT(element_copy);)
FAKE(519c4c, c->x[0] = AT(new_node);)
FAKE(51e164, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(4b92f8, fx_note(c->x[0]); c->x[0] = fx_next() & 1;)
FAKE(4b945c, fx_note(c->x[0]); c->x[0] = AT(tree);)
FAKE(4b93d8, fx_note(c->x[0]); c->x[0] = AT(tree);)
FAKE(4b936c, fx_note(c->x[0]); c->x[0] = 0x1234;)
FAKE(51f20c, fx_note(c->x[0]); fx_note(c->x[1]);)
FAKE(51ef9c, fx_note(c->x[0]); fx_note(W(1)); c->x[0] = fx_next() % 64;)
FAKE(51ef94, fx_note(c->x[0]); c->x[0] = AT(bones);)
/* RslMatrixInvert, RslMatrixTransform and RslV3TransformPoints are ports (engine/src/rsl.rs) that call this first; their
 * own test (porttest_rsl) runs them for real. */
int porttest_matrix_faked(uint32_t address, CPU *c) {
    if (!fx.on || porttest_rsl_active) return 0;
    fx_note(address);
    if (address == 0x51bd40) note_floats(c->x[1], 16), fill_floats(c->x[0], 16);
    if (address == 0x51baf0) note_floats(c->x[0], 16), fx_note(c->x[1]), fx_note((uint32_t)c->x[2]), fill_floats(c->x[0], 16);
    if (address == 0x515eac) note_floats(c->x[1], 4), fx_note((uint32_t)c->x[2]), note_floats(c->x[3], 16), fill_floats(c->x[0], 3);
    return 1;
}

/* virtual methods */
static void v_note(CPU *c) { fx_note(c->x[0]); }
static void v_instance(CPU *c) { fx_note(c->x[0]); c->x[0] = AT(instance); }
static void v_anim(CPU *c) { fx_note(c->x[0]); c->x[0] = fx_next() & 1 ? ~0ull : fx_next() & 3; }
static void v_write_model(CPU *c) { fx_note(c->x[0]); fx_note(c->x[1]); c->x[0] = fx_next() & 1; }
static void v_write(CPU *c) { fx_note(c->x[0]); fx_note(c->x[1]); }

/* ---- saved globals ------------------------------------------------------------------------------------------------ */

static struct { uint64_t at; int n; } saved[24];
static int nsaved;
static uint8_t store[0x10000];
static size_t stored;
static void keep(uint64_t at, int n) {
    if (nsaved == 24 || stored + n > sizeof store) { rt_log("porttest: models keep overflow\n"); abort(); }
    saved[nsaved].at = at;
    saved[nsaved++].n = n;
    memcpy(store + stored, (void *)(uintptr_t)at, n);
    stored += n;
}
static void put_back(void) {
    size_t off = 0;
    for (int i = 0; i < nsaved; i++) memcpy((void *)(uintptr_t)saved[i].at, store + off, saved[i].n), off += saved[i].n;
}

/* ---- random worlds ------------------------------------------------------------------------------------------------ */

static void copy_name(char *to) {
    static const char *pool[8] = {"abc", "ABC", "lamp", "lamp_nt", "lamp_dy", "wall_nt_x", "null", "NuLl"};
    strcpy(to, pool[fx_rnd(8)]);
}
static uint64_t model(int i) { return AT(models[i]); }

static void make(void) {
    fx_noise(AT(models), sizeof models);
    fx_noise(AT(cols), sizeof cols);
    fx_noise(AT(elements), sizeof elements);
    fx_noise(AT(geometry), sizeof geometry);
    fx_noise(AT(frames), sizeof frames);
    fx_noise(AT(arena), sizeof arena);
    fx_noise(AT(fx_objects), sizeof fx_objects);
    fx_noise(AT(instance), sizeof instance);
    fx_noise(AT(element_copy), sizeof element_copy);
    fx_noise(AT(new_node), sizeof new_node);
    fx_noise(AT(tree), sizeof tree);
    fx_noise(AT(bones), sizeof bones);
    for (int i = 0; i < 4; i++) copy_name(names[i]);
    for (int i = 0; i < 4; i++) {
        M64(AT(elements[i]) + 8) = AT(frames[i]);
        M64(AT(elements[i]) + 0x28) = AT(geometry[i]);
        array[i] = fx_rnd(4) ? AT(elements[i]) : 0;
        M64(AT(tex_entries) + i * 0x20) = AT(nodes[0]);
        M16(AT(tex_entries) + i * 0x20 + 8) = 100;
        M16(AT(tex_entries) + i * 0x20 + 10) = 100;
        tex_flags[i] = 0;
    }
    M64(AT(instance) + 8) = AT(frames[0]);
    for (int i = 0; i < NMODELS; i++) {
        uint64_t m = model(i);
        static const uint16_t ref_counts[4] = {0, 1, 2, 0xffff};
        M64(m) = AT(vtable);
        M64(m + 0x20) = fx_rnd(3) ? AT(text) : 0;
        M8(m + 0x28) = fx_rnd(2) ? 3 : fx_rnd(8);
        M8(m + 0x2a) = fx_rnd(2);
        M64(m + 0x30) = fx_rnd(3) ? AT(cols[i]) : 0;
        M16(m + 0x38) = fx_rnd(2) ? 0xffff : (uint16_t)fx_rnd(0x10000);
        M16(m + 0x3c) = ref_counts[fx_rnd(4)];
        M16(m + 0x3e) = 1 + fx_rnd(3);
        ptrs[i] = fx_rnd(5) ? m : 0;
    }
    M64(GOT_(0x7f8fb0)) = AT(ptrs);
    M32(GOT_(0x7f8fa0)) = fx_rnd(NMODELS + 1);
    M8(GOT_(0x7f9000)) = fx_rnd(2);
    tex_pool[0] = AT(tex_entries);
    tex_pool[1] = AT(tex_flags);
    M64(GOT_(0x7f99d8)) = AT(tex_pool);
    anim_manager[1] = AT(anim_blocks) + 0x28;
    M64(GOT_(0x7f8fc0)) = AT(anim_manager);
    fx_noise(AT(anim_blocks), sizeof anim_blocks);
}

static void watch(void) {
    fx_reset_ranges();
    fx_watch(AT(models), sizeof models);
    fx_watch(AT(cols), sizeof cols);
    fx_watch(AT(elements), sizeof elements);
    fx_watch(AT(geometry), sizeof geometry);
    fx_watch(AT(frames), sizeof frames);
    fx_watch(AT(arena), sizeof arena);
    fx_watch(AT(fx_objects), sizeof fx_objects);
    fx_watch(AT(new_node), sizeof new_node);
    fx_watch(AT(tree), sizeof tree);
    fx_watch(AT(array), sizeof array);
    fx_watch(AT(tex_entries), sizeof tex_entries);
    fx_watch(AT(anim_blocks), sizeof anim_blocks);
    fx_watch(AT(record), sizeof record);
    fx_watch(AT(name_data), sizeof name_data);
    fx_watch(AT(text), sizeof text);
}

/* IDE entries: some models of the table, a terminator, and names that repeat */
static void make_ide(void) {
    unsigned used = fx_rnd(10);
    for (unsigned i = 0; i <= used; i++) {
        uint64_t e = IDE + i * 0x1a;
        static const char *pool[3] = {"house", "House", "tower"};
        strcpy((char *)(uintptr_t)(e + 3), pool[fx_rnd(3)]);
        M16(e + 0x18) = i == used ? 0xffff : fx_rnd(8) == 0 ? (uint16_t)(0x8000 + fx_rnd(4)) : fx_rnd(NMODELS + 2);
    }
}

static void args(uint64_t a0, uint64_t a1, uint64_t a2) {
    FX_ARGS(a0, a1, a2, 0);
}

/* ---- tests -------------------------------------------------------------------------------------------------------- */

static void base_tests(CPU *c) {
    int i = fx_rnd(NMODELS);
    uint64_t m = model(i), writer = 0x5000 + fx_rnd(16);
    static const uint32_t shared[10] = {0x7fae18, 0x7fae10, 0x7f9358, 0x7fae08, 0x7fae00,
                                        0x7fadf8, 0x7fadf0, 0x7fade8, 0x7fade0, 0x7fadd8};
    args(m, fx_next(), 0);
    FX_TEST(469dd8, 64);
    M64(m) = AT(vtable); /* the constructor and destructors store the game's own vtable: put the fake one back */
    args(m, 0, 0);
    FX_TEST(469e44, 0);
    FX_TEST(469ec4, 0);
    M32(GOT_(0x7fb4f8)) = rand();
    args(m, AT(arena) + 64 * fx_rnd(32), 0);
    FX_TEST(469f24, 0);
    args(m, 0, 0);
    FX_TEST(469fa4, 0);
    M16(m + 0x3e) = 1 + fx_rnd(3);
    FX_TEST(469fb0, 32);
    FX_TEST(469fb8, 0);
    FX_TEST(469fc0, 0);
    FX_TEST(469fc8, 0);
    FX_TEST(469fd0, 0);
    copy_name(names[0]);
    M64(m + 0x20) = AT(text);
    args(m, AT(names[0]), 0);
    FX_TEST(46a010, 0);

    /* Write: each of the shared collision models, or an own one */
    M64(GOT_(0x7f9348)) = AT(arena) + 0x100 * fx_rnd(4);
    unsigned k = fx_rnd(20);
    if (k < 5) M64(m + 0x30) = GOT_(0x7f91a8) + 0x80 * k;
    else if (k < 15) M64(m + 0x30) = GOT_(shared[k - 5]);
    else if (k < 18) M64(m + 0x30) = M64(GOT_(0x7f9348)) + 0x80 * (k - 15);
    M8(m + 0x2a) = fx_rnd(3) == 0;
    args(m, writer, 0);
    FX_TEST(46a060, 0);
    FX_TEST(46a1dc, 64);
    args(m, 0, 0);
    M64(m + 0x20) = fx_rnd(3) ? AT(text) : 0;
    FX_TEST(46a1e4, 0);
    FX_TEST(46a228, 0);
    M64(m) = AT(vtable);
    FX_TEST(46a240, 0);
    FX_TEST(46a244, 0);
    FX_TEST(46a248, 64);
}

#define RC_PAIR(a, b) do { args(m, writer, 0); FX_TEST(a, 0); FX_TEST(b, 0); } while (0)

static void plain_tests(CPU *c) {
    uint64_t m = model(fx_rnd(NMODELS)), writer = 0x5000 + fx_rnd(16);
    RC_PAIR(46bb64, 46bbb0);
    RC_PAIR(486eb4, 486f00);
    RC_PAIR(486fc8, 487014);
    RC_PAIR(48f2e8, 48f334);
    RC_PAIR(496b98, 496be4);
    RC_PAIR(4b579c, 4b57e8);
    RC_PAIR(4b7a78, 4b7ac4);
    args(m, 0, 0);
    FX_TEST(46c29c, 0);
    FX_TEST(486f50, 0);
    FX_TEST(487060, 0);
    FX_TEST(497694, 0);
    FX_TEST(4b5908, 0);
    FX_TEST(4b7b1c, 0);
    FX_TEST(486f4c, 0);
    FX_TEST(48f778, 0);
    FX_TEST(48f77c, 0);
    args(m, fx_next(), 0);
    FX_TEST(4b5858, 0);
    FX_TEST(4b590c, 64);
    FX_TEST(4b7b10, 32);
    FX_TEST(4b7b18, 0);
    FX_TEST(4b7b20, 64);
}

static void group_tests(CPU *c) {
    int i = fx_rnd(NMODELS);
    uint64_t m = model(i), writer = 0x5000 + fx_rnd(16);
    uint64_t group = fx_rnd(4) ? AT(elements[fx_rnd(4)]) : 0;
    M64(m + 0x40) = group;
    args(m, 0, 0);
    FX_TEST(46bc28, 0);
    FX_TEST(46bdd4, 64);
    args(m, AT(frames[1]), 0);
    FX_TEST(46bd7c, 64);
    args(m, AT(elements[fx_rnd(4)]), 0);
    FX_TEST(46bcc8, 32);

    copy_name(names[0]);
    args(m, AT(names[0]), 0);
    FX_TEST(46be4c, 0);
    args(m, 0, 0);
    M64(m + 0x48) = fx_rnd(5) == 0 ? ~0ull : fx_rnd(4) ? AT(names[1]) : 0;
    if (M64(m + 0x48)) FX_TEST(46bea4, 0);
    FX_TEST(46c2a0, 64);
    FX_TEST(46c2a8, 64);
    args(AT(elements[0]), fx_next(), 0);
    FX_TEST(46bee8, 64);

    /* the searches */
    name_data[0] = AT(names[fx_rnd(4)]);
    name_data[1] = 0;
    args(AT(nodes[0]), AT(name_data), 0);
    FX_TEST(46bf0c, 64);
    FX_TEST(46bf78, 64);
    name_data[0] = fx_rnd(5);
    FX_TEST(46bff0, 64);
    args(AT(nodes[1]), AT(array) - 8, 0);
    FX_TEST(46c054, 64);
    M64(AT(elements[2]) + 8) = AT(frames[2]);
    args(AT(elements[2]), fx_rnd(40), 0);
    FX_TEST(46c098, 64);
    int n = fx_rnd(4);
    static uint8_t ids[5 * 16];
    fx_noise(AT(ids), sizeof ids);
    for (int k = 0; k < 5; k++) M64(AT(ids) + 16 * k) = k < n ? AT(names[fx_rnd(4)]) : 0;
    M64(m + 0x40) = AT(elements[fx_rnd(4)]);
    args(m, AT(ids), 0);
    FX_TEST(46c10c, 0);

    M64(m + 0x40) = group;
    M8(m + 0x2a) = 1;
    args(m, writer, 0);
    FX_TEST(46c1d0, 0);
    FX_TEST(46c21c, 64);
    args(m, fx_next(), fx_next());
    FX_TEST(46c248, 0);
}

static void simple_tests(CPU *c) {
    int i = fx_rnd(NMODELS);
    uint64_t m = model(i), writer = 0x5000 + fx_rnd(16);
    M64(m + 0x40) = fx_rnd(4) ? AT(array) : 0;
    M8(m + 0x54) = fx_rnd(4);
    args(m, 0, 0);
    FX_TEST(487064, 64);
    args(m, (uint32_t)((int)fx_rnd(5) - 1), 0);
    FX_TEST(496e08, 64);
    args(m, fx_rnd(3), AT(elements[fx_rnd(4)]));
    FX_TEST(496c30, 0);
    fx_noise(AT(text), 12);
    args(m, AT(text), 0);
    FX_TEST(496e98, 0);
    args(m, AT(frames[1]), 0);
    FX_TEST(496eb4, 64);
    args(m, 0, 0);
    FX_TEST(496f20, 64);

    make_ide();
    static const float lods[10] = {-50.0f, -0.0f, 0.0f, 299.5f, 300.0f, 300.5f, 900.0f, 1e9f, NAN, INFINITY};
    MF32(m + 0x48) = fx_rnd(3) ? lods[fx_rnd(10)] : fx_anyf(-100, 1000);
    M64(m + 0x58) = fx_rnd(4) ? 0 : model(0);
    MF32(GOT_(0x7f9190) + 0xf0) = 0.25f + fx_anyf(0, 4);
    for (int k = 0; k < NMODELS; k++) {
        uint64_t o = model(k);
        M8(o + 0x54) = 1 + fx_rnd(3);
        for (int d = 0; d < 3; d++) MF32(o + 0x48 + 4 * d) = k == i ? MF32(o + 0x48 + 4 * d) : fx_anyf(0, 2000);
    }
    if (M32(GOT_(0x7f8fa0)) == 0) M32(GOT_(0x7f8fa0)) = NMODELS;
    args(m, 0, 0);
    FX_TEST(496f78, 0);
    FX_TEST(497114, 0);

    M64(m + 0x40) = fx_rnd(5) ? AT(array) : 0;
    M8(m + 0x54) = fx_rnd(4);
    M8(m + 0x2a) = 1;
    args(m, writer, 0);
    FX_TEST(497314, 0);
    if (fx_rnd(8)) array[0] = AT(elements[0]);
    FX_TEST(497394, 64);
    M8(m + 0x54) = fx_rnd(4);
    args(m, AT(array), fx_next());
    FX_TEST(4974b8, 0);
    M64(m + 0x40) = fx_rnd(5) ? AT(array) : 0;
    M8(m + 0x54) = fx_rnd(4);
    args(m, 0, 0);
    FX_TEST(497548, 0);

    /* CTimeModelInfo::FindOtherTimeModel */
    static const char *asked[6] = {"lamp_nt", "lamp_dy", "lamp", "x_nt_y", "_dy", ""};
    static const char *other[6] = {"lamp_dy", "lamp_nt", "lamp", "x_dy", "_nt", "abc"};
    unsigned k = fx_rnd(6);
    strcpy(names[2], asked[k]);
    strcpy(text, fx_rnd(5) ? other[k] : "nothing");
    extern void G_383ca8(CPU *);
    CPU t = *c;
    t.x[0] = AT(text);
    G_383ca8(&t);
    for (int j = 0; j < NMODELS; j++)
        if (fx_rnd(2)) M32(model(j) + 0x18) = (uint32_t)t.x[0];
    args(m, AT(names[2]), 0);
    FX_TEST(497214, 64);
}

static void ped_tests(CPU *c) {
    int i = fx_rnd(NMODELS);
    uint64_t m = model(i), writer = 0x5000 + fx_rnd(16);
    uint64_t group = AT(elements[1]);
    fx_noise(NODES, 0x140);
    for (int k = 0; k < 10; k++)
        for (int d = 0; d < 2; d++) MF32(NODES + 0x20 * k + 0x10 + 4 * d) = fx_anyf(-2, 2);
    M64(AT(elements[1]) + 8) = AT(frames[1]);
    M64(m + 0x40) = fx_rnd(4) ? AT(elements[2]) : 0;
    M64(m + 0x60) = fx_rnd(3) ? AT(cols[i]) : 0;
    M64(AT(cols[i]) + 0x40) = AT(arena) + 0x1c00;
    args(m, 0, 0);
    FX_TEST(48f294, 0);
    FX_TEST(48fb80, 0);
    M64(m) = AT(vtable);
    args(m, group, 0);
    FX_TEST(48f380, 32);
    FX_TEST(48f404, 32);
    M64(m + 0x60) = fx_rnd(3) ? AT(cols[i]) : 0;
    FX_TEST(48f7b0, 64);
    /* the world variant goes on after creating the model: with no model yet, the new one is in fx_objects */
    FX_TEST(48f904, 64);
    args(m, 0, 0);
    FX_TEST(48f60c, 0);
    M64(GOT_(0x7f9348)) = AT(arena) + 0x100 * fx_rnd(4);
    args(m, writer, 0);
    FX_TEST(48fa24, 0);
    FX_TEST(48fa8c, 64);
    record[0] = fx_next();
    record[1] = fx_next();
    args(m, AT(record), fx_next());
    FX_TEST(48fb34, 0);
}

void porttest_models(CPU *c) {
    fx.failures = 0;
    nsaved = 0;
    stored = 0;
    keep(GOT_(0x7f8fa0), 4);
    keep(GOT_(0x7f8fb0), 8);
    keep(GOT_(0x7f8fc0), 8);
    keep(GOT_(0x7f9000), 1);
    keep(GOT_(0x7f99d8), 8);
    keep(GOT_(0x7f9348), 8);
    keep(GOT_(0x7fb4f8), 4);
    keep(GOT_(0x7f9190) + 0xf0, 4);
    keep(IDE, IDE_BYTES);
    keep(NODES, 0x140);

    vtable[0x18 / 8] = rt_thunk(v_note, "v_shutdown");
    vtable[0x20 / 8] = rt_thunk(v_instance, "v_instance");
    vtable[0x48 / 8] = rt_thunk(v_anim, "v_anim");
    vtable[0x58 / 8] = rt_thunk(v_note, "v_delete_object");
    vtable[0x68 / 8] = rt_thunk(v_write_model, "v_write_model");
    vtable[0x70 / 8] = rt_thunk(v_write, "v_write");

    active = 1;
    for (int it = 0; it < 3000; it++) {
        make();
        watch();
        base_tests(c);
        make();
        watch();
        plain_tests(c);
        make();
        watch();
        group_tests(c);
        make();
        watch();
        simple_tests(c);
        make();
        watch();
        ped_tests(c);
    }
    active = 0;
    put_back();
    rt_log("porttest: models done, %d mismatches\n", fx.failures);
}
