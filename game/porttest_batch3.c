/* Port tests for engine/src/radar_draw.rs (and Initialise / ClearBlipForEntity of radar_state.rs), run once at
 * start-up. Every case runs the original and the port on the same random memory. Nothing reaches the renderer: render
 * states, shaders and vertices are recorded, as are textures, 3D markers and the player queries. */
#include "porttest_fx.h"

#define AT(x) ((uint64_t)(uintptr_t)(x))
#define VAR(slot) GOT_(slot)
#define W(n) ((uint32_t)c->x[n])
#define BLIP(i) (VAR(0x7f9f48) + 0x3c * (uint64_t)(i))
#define SPRITE(k) GOT_(0x7f9f80 + 8 * (uint64_t)(k))

static int has_ped, has_vehicle;
static int on; /* this file's test is running: porttest_batch3_fake answers the callees porttest.c also fakes */
static uint8_t vehicles[4 * 0x7b0], peds[4 * 0xdc0], objects[4 * 0x270], flags[4];
static uint64_t vehicle_pool[4], ped_pool[4], object_pool[4], model_ptrs[4], tex_pool[4];
static uint8_t models[4][0x40], cols[4][0x30], textures[64][0x100], owners[64][0x100], rasters[64][0x40];
static uint8_t txd_entries[65 * 0x20], txd_flags[64], lists[64][0x10], images[64][0x10];
static uint8_t player_ped[0xdc0], player_vehicle[0x7b0], speed[16], centre[16], map[0xa0], fresh_textures[64 * 0x100];
static uint8_t quad[64], clipped[128], line[16];

int porttest_batch3_fake(uint32_t addr, CPU *c) {
    if (!on || !fx.on) return 0;
    switch (addr) {
    case 0x354150: fx_note(addr); c->x[0] = has_ped ? AT(player_ped) : 0; return 1;
    case 0x354114: fx_note(addr); c->x[0] = has_vehicle ? AT(player_vehicle) : 0; return 1;
    case 0x516a40: /* Draw2DPrimitive: the vertices are what the sprite functions produce */
        fx_note(addr), fx_note(W(0)), fx_note(W(2)), fx_bytes(c->x[1], 16 * W(2));
        return 1;
    case 0x555728: /* texture lookup by name */
        fx_note(addr);
        fx_bytes(c->x[1], (int)strlen((const char *)(uintptr_t)c->x[1]));
        c->x[0] = fx_next() % 3 ? 0 : AT(owners[fx_next() % 64]);
        return 1;
    case 0x5187f8: /* RslTextureRead */
        fx_note(addr);
        fx_bytes(c->x[0], (int)strlen((const char *)(uintptr_t)c->x[0]));
        c->x[0] = AT(textures[fx_next() % 64]);
        return 1;
    case 0x518718: /* RslTextureCreate */
        fx_note(addr);
        c->x[0] = AT(fresh_textures) + 0x100 * (fx_next() % 64);
        return 1;
    }
    return 0;
}

FAKE(3545a8, c->x[0] = AT(speed);)                                  /* FindPlayerSpeed */
FAKE(35477c, c->v[0].f[0] = (float)(fx_next() % 700) / 100.0f - 3.5f;) /* FindPlayerHeading */
FAKE(3546fc, c->x[0] = AT(centre);)                                 /* FindPlayerCentreOfWorld_NoSniperShift */
FAKE(3df41c, c->x[0] = fx_next() % 2;)                              /* CTheScripts::IsPlayerOnAMission */
FAKE(49ce58, fx_note(W(0)); fx_note(W(1)); fx_bytes(c->x[2], 16); for (int k = 3; k < 8; k++) fx_note(W(k) & 0xff);
     for (int k = 0; k < 3; k++) fx_note((uint32_t)c->v[k].d[0]); fx_note(M16(c->x[31])); fx_note(M64(c->x[31] + 8));
     fx_note(M8(c->x[31] + 16)); fx_note(M8(c->x[31] + 24));)       /* C3dMarkers::PlaceMarker */
FAKE(49debc, fx_note(W(0)); fx_note(W(1)); fx_bytes(c->x[2], 12); for (int k = 3; k < 8; k++) fx_note(W(k) & 0xffff);
     for (int k = 0; k < 2; k++) fx_note((uint32_t)c->v[k].d[0]); fx_note(M16(c->x[31]));) /* PlaceMarkerSet */
FAKE(4a27e0, )                                                      /* SetSprite2DShader */
FAKE(4b8eac, fx_note(c->x[0]); c->x[0] = fx_next() % 4 ? AT(textures[fx_next() % 64]) : 0;) /* GetFirstTexture */
FAKE(54e530, fx_note(c->x[0]);)                                     /* RadarMap::RadarMap */
FAKE(54f810, fx_note(c->x[0]); c->v[0].f[0] = (float)(fx_next() % 100) / 100.0f;) /* GetZoomPercentage */
FAKE(580868, fx_note(W(1) & 1); fx_note(W(2) & 1); fx_note(W(3) & 1);) /* ScopedTextureAddressParamaters */
FAKE(580880, )                                                      /* ~ScopedTextureAddressParamaters */

/* what the functions read or write, by GOT slot and by static address */
static const struct { uint32_t slot; int n; } vars[] = {
    { 0x7f9f50, 4 }, { 0x7f9f58, 1 }, { 0x7f9f60, 256 }, { 0x7f9f68, 64 }, { 0x7f9f70, 1 }, { 0x7f9f78, 1 },
    { 0x7fa170, 8 }, { 0x7fa178, 1 }, { 0x7fa180, 1 }, { 0x7fa188, 4 }, { 0x7fa190, 75 * 8 }, { 0x7fa198, 2 },
    { 0x7fa1a0, 4 }, { 0x7fa1a8, 4 }, { 0x7fa1b0, 1 }, { 0x7fa1b8, 1 }, { 0x7fa1c0, 64 * 8 }, { 0x7fa1c8, 4 },
    { 0x7fa1d0, 4 }, { 0x7fa1d8, 1 }, { 0x7fa1e0, 8 }, { 0x7fc9d8, 8 }, { 0x7f9640, 1 }, { 0x7f9118, 1 },
    { 0x7f9120, 0x1a0 }, { 0x7f9720, 8 }, { 0x7f9a38, 8 }, { 0x7f9a40, 8 }, { 0x7f99d8, 8 }, { 0x7f8fb0, 8 },
};
static const struct { uint32_t at; int n; } fixed[] = {
    { 0x8577a8, 8 }, { 0x8578f0, 1 }, { 0x8578f4, 5 }, { 0x8578fc, 12 }, { 0x857908, 4 }, { 0x811f98, 1 },
};

static float near_edge(void) {
    static const float special[] = { 0.99f, -0.99f, 1.0f, -1.0f, 0.0f, NAN };
    return fx_rnd(3) == 0 ? special[fx_rnd(6) % (fx_rnd(20) ? 5 : 6)] : fx_anyf(-2.5f, 2.5f);
}
static int chance(unsigned n) { return fx_rnd(n) == 0; }

static void random_screen(void) {
    const uint64_t menu = VAR(0x7f92c0), camera = VAR(0x7f9190);
    M8(menu + 0x11) = chance(3);
    M8(menu + 0x14) = 1; /* hud.rs draws the radar its own way off the menu map, and is not set up this early */
    MF32(menu + 0x1c) = fx_anyf(0.5f, 2), MF32(menu + 0x20) = fx_anyf(0, 600), MF32(menu + 0x24) = fx_anyf(0, 400);
    M8(camera + 0x85) = chance(12);
    int active = fx_rnd(3);
    M8(camera + 0x8f) = active;
    M16(camera + 0x298 * active + 0x1bc) = chance(3) ? 1 : fx_rnd(20);
    M64(camera + 0x298 * active + 0x3f0) = AT(player_vehicle);
    MF32(camera + 0x10) = fx_anyf(-1, 1), MF32(camera + 0x14) = fx_anyf(-1, 1);
    MF32(camera + 0x298 * active + 0x35c) = fx_anyf(-9, 9), MF32(camera + 0x298 * active + 0x360) = fx_anyf(-9, 9);
    M8(VAR(0x7f9640)) = !chance(12), M8(VAR(0x7fa180)) = !chance(12);
    M8(VAR(0x7f9f58)) = chance(6) ? 255 : rand(), M8(VAR(0x7fa178)) = rand();
    M8(VAR(0x7f9f70)) = !chance(5);
    MF32(VAR(0x7f9f50)) = fx_anyf(96, 1000);
    M8(VAR(0x7fa1b0)) = chance(3), M8(VAR(0x7fa1d8)) = chance(5), M8(VAR(0x7fa1b8)) = fx_rnd(2);
    MF32(G_BASE + 0x8577a8) = fx_anyf(-100, 100), MF32(G_BASE + 0x8577ac) = fx_anyf(-100, 100);
    float angle = fx_anyf(-4, 4);
    MF32(G_BASE + 0x8578fc) = angle, MF32(G_BASE + 0x857900) = sinf(angle), MF32(G_BASE + 0x857904) = cosf(angle);
    M32(VAR(0x7fa1d0)) = 100000 + fx_rnd(2000);
    /* the times of the last blink, with the exact limits of both among them */
    static const uint32_t ages[] = { 199, 200, 201, 499, 500, 501, 600, 601, 602 };
    M32(G_BASE + 0x8578f4) = M32(VAR(0x7fa1d0)) - (chance(2) ? ages[fx_rnd(9)] : fx_rnd(2000));
    M32(G_BASE + 0x857908) = M32(VAR(0x7fa1d0)) - (chance(2) ? ages[fx_rnd(9)] : fx_rnd(2000));
    M8(G_BASE + 0x8578f8) = fx_rnd(4), M8(G_BASE + 0x811f98) = fx_rnd(2);
    for (int i = 0; i < 4; i++) M8(VAR(0x7fa1c8) + i) = chance(3);
    int count = fx_rnd(8);
    M16(VAR(0x7fa198)) = count;
    for (int k = 0; k < 75; k++) {
        uint64_t e = VAR(0x7fa190) + 8 * k;
        M16(e) = chance(3) ? (uint16_t)-1 : chance(3) ? (uint16_t)-2 : fx_rnd(64);
        M8(e + 4) = chance(2) ? 0xff : 0x7f, M8(e + 5) = chance(2) ? 0 : 0x48, M8(e + 6) = chance(2) ? 0 : 0x4d;
        M8(e + 7) = rand();
    }
    for (int k = 0; k < 3; k++) MF32(AT(centre) + 4 * k) = fx_anyf(-60, 60);
    for (int k = 0; k < 3; k++) MF32(AT(speed) + 4 * k) = chance(3) ? 0.0f : fx_anyf(-0.8f, 0.8f);
    M64(VAR(0x7fa170)) = chance(3) ? 0 : AT(map);
    M8(AT(map) + 0x50) = fx_rnd(2), M8(AT(map) + 0x78) = fx_rnd(2);
    MF32(AT(map) + 0x80) = fx_anyf(-900, 900), MF32(AT(map) + 0x84) = fx_anyf(-900, 900);
    for (int k = 0x20; k < 0x28; k += 4) MF32(AT(player_vehicle) + k) = chance(3) ? 0.0f : fx_anyf(-1, 1);
    MF32(AT(player_ped) + 0x40) = fx_anyf(-60, 60), MF32(AT(player_ped) + 0x44) = fx_anyf(-60, 60);
    M8(VAR(0x7f9118)) = 0;
    has_ped = !chance(5), has_vehicle = fx_rnd(2);
    M64(VAR(0x7f9120) + 8) = chance(3) ? 0 : AT(player_vehicle);
}

/* pools whose handle 0xSS22 is slot SS */
static void random_entities(void) {
    fx_noise(AT(vehicles), sizeof vehicles);
    fx_noise(AT(peds), sizeof peds);
    fx_noise(AT(objects), sizeof objects);
    for (int i = 0; i < 4; i++) {
        flags[i] = 0x22;
        uint64_t e[3] = { AT(vehicles) + 0x7b0 * i, AT(peds) + 0xdc0 * i, AT(objects) + 0x270 * i };
        for (int k = 0; k < 3; k++) {
            MF32(e[k] + 0x40) = fx_anyf(-700, 700), MF32(e[k] + 0x44) = fx_anyf(-700, 700);
            MF32(e[k] + 0x48) = fx_anyf(-30, 30), MF32(e[k] + 0x4c) = fx_anyf(-1, 1);
            M16(e[k] + 0x7c) = fx_rnd(4);
        }
        M8(e[1] + 0x618) = chance(3);
        M64(e[1] + 0x610) = AT(vehicles) + 0x7b0 * fx_rnd(4);
    }
    for (int i = 0; i < 4; i++) MF32(AT(cols[i]) + 0x28) = fx_anyf(0.2f, 6);
}

/* `always`: every ped and object handle names an entity, which Draw3dMarkers assumes */
static void random_blips(int always) {
    static const uint16_t sprites[] = { 0, 0, 0, 1, 2, 16, 18, 19, 25, 27, 30, 0x31, 0x31, 40 };
    fx_noise(BLIP(0), 75 * 0x3c);
    for (int i = 0; i < 75; i++) {
        uint64_t b = BLIP(i);
        uint32_t type = fx_rnd(8);
        M32(b) = fx_rnd(10);
        M32(b + 4) = type;
        M32(b + 8) = (1 + fx_rnd(3)) << 8 | 0x22;
        if (!always || type == 1) M32(b + 8) = chance(6) ? fx_rnd(0x100) : M32(b + 8) | (chance(8) ? 1 : 0);
        for (int k = 0xc; k <= 0x14; k += 4) MF32(b + k) = fx_anyf(-700, 700);
        if (chance(4)) MF32(b + 0xc) = fx_anyf(-12000, 12000);
        for (int k = 0x18; k <= 0x24; k += 4) MF32(b + k) = fx_anyf(-700, 700);
        M8(b + 0x2a) = fx_rnd(2), M8(b + 0x2b) = !chance(6), M8(b + 0x2c) = chance(4), M8(b + 0x3a) = chance(8);
        MF32(b + 0x30) = fx_anyf(0.9f, 1.3f);
        M16(b + 0x34) = fx_rnd(12);
        M16(b + 0x36) = fx_rnd(4);
        M16(b + 0x38) = sprites[fx_rnd(14)];
    }
}

static void random_images(void) {
    for (int i = 0; i < 64; i++) {
        M64(AT(images[i])) = AT(textures[fx_rnd(64)]);
        M64(AT(textures[i]) + 0x68) = chance(3) ? 0 : AT(owners[i]);
        M64(AT(owners[i]) + 0xf0) = chance(3) ? 0 : AT(rasters[i]);
        M64(VAR(0x7fa1c0) + 8 * i) = AT(images[i]); /* drawn without a null check */
    }
}

static void watch(void) {
    fx_reset_ranges();
    fx_watch(BLIP(0), 75 * 0x3c);
    for (unsigned i = 0; i < sizeof vars / sizeof *vars; i++)
        if (vars[i].slot != 0x7fa1c0) fx_watch(VAR(vars[i].slot), vars[i].n);
    for (unsigned i = 0; i < sizeof fixed / sizeof *fixed; i++) fx_watch(G_BASE + fixed[i].at, fixed[i].n);
}
static void watch_images(void) {
    watch();
    for (int k = 0; k < 62; k++) fx_watch(SPRITE(k), 8);
    fx_watch(AT(rasters), sizeof rasters);
    fx_watch(AT(fresh_textures), sizeof fresh_textures);
}

static void args(uint64_t a0, uint64_t a1, uint64_t a2, uint64_t a3, uint64_t a4) {
    FX_ARGS(a0, a1, a2, a3);
    fx.x[4] = a4;
}

static void test_shapes(CPU *c) {
    for (int it = 0; it < 1500; it++) {
        random_screen();
        random_images();
        watch();
        fx.s[0] = fx_anyf(-100, 900), fx.s[1] = fx_anyf(-100, 700), fx.s[2] = fx_anyf(0, 12);
        args(rand(), rand(), rand(), rand(), fx_rnd(4));
        FX_TEST(358dc8, 0);
        args(fx_rnd(12), rand(), rand(), rand(), rand());
        FX_TEST(35bcf0, 0);
        args(fx_rnd(64), rand(), rand(), rand(), rand());
        FX_TEST(359264, 0);
        fx.s[2] = fx_anyf(-8, 8);
        args(AT(images[fx_rnd(64)]), rand(), rand(), rand(), rand());
        FX_TEST(35abb8, 0);
        fx.s[2] = fx_anyf(-8, 8);
        FX_TEST(35ada8, 0);

        for (int k = 0; k < 8; k++) MF32(AT(quad) + 4 * k) = near_edge();
        fx_noise(AT(clipped), sizeof clipped);
        watch();
        fx_watch(AT(clipped), sizeof clipped);
        args(AT(clipped), AT(quad), 0, 0, 0);
        FX_TEST(35c1a0, 32);

        uint16_t sprite = chance(3) ? (uint16_t)(-1 - (int)fx_rnd(3)) : fx_rnd(64);
        M16(AT(line)) = sprite;
        static const uint32_t colours[] = { 0xff484d, 0x7f0000, 0x5fa06a, 0x007f00, 0x000077, 0x00007f, 0x484dff,
                                            0x808080 };
        uint32_t colour = colours[fx_rnd(8)];
        M8(AT(line) + 4) = colour >> 16, M8(AT(line) + 5) = colour >> 8, M8(AT(line) + 6) = colour;
        if ((int16_t)sprite >= 0 && chance(6)) M64(VAR(0x7fa1c0) + 8 * sprite) = 0;
        watch();
        args((int)fx_rnd(700) - 50, (int)fx_rnd(500) - 50, AT(line), 0, 0);
        FX_TEST(359b94, 32);
    }
}

static void test_map(CPU *c) {
    for (int it = 0; it < 800; it++) {
        random_screen();
        for (int i = 0; i < 64; i++) M32(VAR(0x7f9f60) + 4 * i) = chance(5) ? 0 : fx_rnd(64);
        for (int i = 0; i < 64; i++) {
            txd_flags[i] = chance(8) ? 0x80 : 0;
            M64(AT(txd_entries) + 0x20 * i) = chance(6) ? 0 : AT(lists[i]);
        }
        /* a slot with no list or an empty tile would be a null pointer in both */
        for (int i = 0; i < 64; i++) {
            uint32_t slot = M32(VAR(0x7f9f60) + 4 * i);
            if (slot == 0 || txd_flags[slot] & 0x80) M32(VAR(0x7f9f60) + 4 * i) = 1;
        }
        txd_flags[1] = 0;
        for (int i = 0; i < 64; i++) M64(AT(textures[i]) + 0x68) = AT(rasters[i]);
        M8(VAR(0x7f9f58)) = rand();
        MF32(VAR(0x7f9f50)) = fx_anyf(96, 1400);
        MF32(G_BASE + 0x8577a8) = fx_anyf(-2000, 2000), MF32(G_BASE + 0x8577ac) = fx_anyf(-2000, 2000);
        watch();
        args((int)fx_rnd(12) - 2, (int)fx_rnd(12) - 2, 0, 0, 0);
        FX_TEST(35c530, 0);
    }
}

static void test_blips(CPU *c) {
    for (int it = 0; it < 600; it++) {
        random_screen();
        random_images();
        random_entities();
        random_blips(0);
        watch();
        for (int k = 0; k < 8; k++) {
            args((int)fx_rnd(75), 0, 0, 0, 0);
            FX_TEST(358514, 0);
            args((int)fx_rnd(75), 0, 0, 0, 0);
            FX_TEST(3595e4, 0);
        }
        int i = fx_rnd(75);
        args(M32(BLIP(i) + 4), M32(BLIP(i) + 8), 0, 0, 0);
        FX_TEST(35b898, 0);
        if (it % 3 == 0) {
            random_blips(1);
            watch();
            FX_TEST(35af8c, 0);
            /* the whole pass runs far more than the call log holds unless most blips are free */
            for (int k = 0; k < 75; k++) if (!chance(6)) M8(BLIP(k) + 0x2b) = 0;
            watch();
            FX_TEST(35a440, 0);
        }
        M32(VAR(0x7fa188)) = 1; /* DrawRadarMap, which hud.rs owns, is left out */
        watch();
        FX_TEST(357ec8, 0);
        FX_TEST(3583d8, 0);
    }
}

static void test_textures(CPU *c) {
    for (int it = 0; it < 100; it++) {
        random_screen();
        random_images();
        for (int k = 0; k < 62; k++) M64(SPRITE(k)) = chance(3) ? 0 : AT(textures[fx_rnd(64)]);
        memset(fresh_textures, 0, sizeof fresh_textures);
        watch_images();
        FX_TEST(357924, 0);
        FX_TEST(3575a4, 0);
        if (it % 4 == 0) {
            for (int i = 0; i < 64; i++) M32(VAR(0x7f9f60) + 4 * i) = rand(), M8(VAR(0x7f9f68) + i) = fx_rnd(2);
            M8(G_BASE + 0x8578f0) = fx_rnd(2);
            random_blips(0);
            watch();
            FX_TEST(357360, 0);
        }
    }
}

static uint8_t kept[0x2000], blips[75 * 0x3c], camera_kept[0x298 * 3], menu_kept[0x18];
static uint64_t sprites_kept[62];

void porttest_batch3(CPU *c) {
    const uint64_t menu = VAR(0x7f92c0), camera = VAR(0x7f9190);
    size_t off = 0;
    for (unsigned i = 0; i < sizeof vars / sizeof *vars; i++)
        memcpy(kept + off, (void *)VAR(vars[i].slot), vars[i].n), off += vars[i].n;
    for (unsigned i = 0; i < sizeof fixed / sizeof *fixed; i++)
        memcpy(kept + off, (void *)(G_BASE + fixed[i].at), fixed[i].n), off += fixed[i].n;
    if (off > sizeof kept) { rt_log("porttest: batch3 keep overflow\n"); abort(); }
    memcpy(blips, (void *)BLIP(0), sizeof blips);
    memcpy(camera_kept, (void *)camera, sizeof camera_kept);
    memcpy(menu_kept, (void *)(menu + 0x10), sizeof menu_kept);
    for (int k = 0; k < 62; k++) sprites_kept[k] = M64(SPRITE(k));

    vehicle_pool[0] = AT(vehicles), vehicle_pool[1] = AT(flags);
    ped_pool[0] = AT(peds), ped_pool[1] = AT(flags);
    object_pool[0] = AT(objects), object_pool[1] = AT(flags);
    tex_pool[0] = AT(txd_entries), tex_pool[1] = AT(txd_flags);
    for (int i = 0; i < 4; i++) model_ptrs[i] = AT(models[i]), M64(AT(models[i]) + 0x30) = AT(cols[i]);
    M64(VAR(0x7f9720)) = AT(vehicle_pool), M64(VAR(0x7f9a38)) = AT(ped_pool), M64(VAR(0x7f9a40)) = AT(object_pool);
    M64(VAR(0x7f99d8)) = AT(tex_pool), M64(VAR(0x7f8fb0)) = AT(model_ptrs);

    /* the text CText::Get returns here is printed for real: make it empty */
    extern void G_4c3728(CPU *);
    CPU t = *c;
    fx.on = 1;
    G_4c3728(&t);
    fx.on = 0;
    memset((void *)(uintptr_t)t.x[0], 0, 4);

    uint64_t sp = c->x[31];
    uint8_t stack[16];
    memcpy(stack, (void *)(sp - 16), 16);
    on = 1;
    test_shapes(c);
    test_map(c);
    test_blips(c);
    test_textures(c);
    on = 0;
    memcpy((void *)(sp - 16), stack, 16);

    off = 0;
    for (unsigned i = 0; i < sizeof vars / sizeof *vars; i++)
        memcpy((void *)VAR(vars[i].slot), kept + off, vars[i].n), off += vars[i].n;
    for (unsigned i = 0; i < sizeof fixed / sizeof *fixed; i++)
        memcpy((void *)(G_BASE + fixed[i].at), kept + off, fixed[i].n), off += fixed[i].n;
    memcpy((void *)BLIP(0), blips, sizeof blips);
    memcpy((void *)camera, camera_kept, sizeof camera_kept);
    memcpy((void *)(menu + 0x10), menu_kept, sizeof menu_kept);
    for (int k = 0; k < 62; k++) M64(SPRITE(k)) = sprites_kept[k];
    rt_log("porttest: batch3 done, %d mismatches so far\n", fx.failures);
}
