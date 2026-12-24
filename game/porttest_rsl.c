/* RslMatrix, quaternion rotation and the RslNode hierarchy (LCS_PORT_TEST=1). */
#include "porttest_fx.h"

#define AT(p) ((uint64_t)(uintptr_t)(p))

#define NODES 8
static float matrices[3][16], points[2][40 * 4], vector[4], quat[4];
static uint8_t nodes[NODES][0xe0], objects[4][0x20];

static void noise_floats(float *f, int n, float range) {
    for (int i = 0; i < n; i++) f[i] = fx_anyf(-range, range);
}

static uint64_t node_at(int i) { return AT(nodes[i]); }

/* a tree under node 0 (the last node or two stay on their own), and objects attached to some nodes */
static void fill(void) {
    for (int i = 0; i < 3; i++) noise_floats(matrices[i], 16, fx_rnd(4) == 0 ? 2000.0f : 3.0f);
    noise_floats(points[0], 160, 500.0f), noise_floats(points[1], 160, 500.0f);
    noise_floats(vector, 4, fx_rnd(2) ? 1.0f : 30.0f);
    if (fx_rnd(6) == 0) vector[0] = vector[1] = vector[2] = 0.0f;
    noise_floats(quat, 4, 1.0f);
    memset(nodes, 0, sizeof nodes);
    int attached = NODES - fx_rnd(3);
    for (int i = 0; i < NODES; i++) {
        uint64_t n = node_at(i);
        M8(n + 3) = fx_rnd(3) == 0 ? (uint8_t)rand() : fx_rnd(4);
        noise_floats((float *)(uintptr_t)(n + 0x20), 32, 5.0f);
        M64(n + 0x10) = n + 0x10, M64(n + 0x18) = n + 0x10;
        M64(n + 0xb0) = n;
        if (i > 0 && i < attached) {
            uint64_t parent = node_at(fx_rnd(i));
            M64(n + 8) = parent, M64(n + 0xb0) = node_at(0);
            M64(n + 0xa8) = M64(parent + 0xa0), M64(parent + 0xa0) = n;
        }
    }
    memset(objects, 0, sizeof objects);
    for (int i = 0; i < 4; i++) {
        if (fx_rnd(3) == 0) continue;
        uint64_t o = AT(objects[i]), n = node_at(fx_rnd(NODES)), head = n + 0x10, first = M64(head);
        M64(o + 8) = n, M64(o + 0x10) = first, M64(o + 0x18) = head, M64(first + 8) = o + 0x10, M64(head) = o + 0x10;
    }
}

static void watch(void) {
    fx_reset_ranges();
    fx_watch(AT(matrices), sizeof matrices);
    fx_watch(AT(points), sizeof points);
    fx_watch(AT(quat), sizeof quat);
    fx_watch(AT(nodes), sizeof nodes);
    fx_watch(AT(objects), sizeof objects);
}

void porttest_rsl(CPU *c) {
    int before = fx.failures;
    porttest_rsl_active = 1;
#define RUN(addr, bits, a0, a1, a2) \
    do { fill(); watch(); porttest_real = 0x##addr; FX_ARGS(a0, a1, a2, 0); FX_TEST(addr, bits); } while (0)
#define M(i) AT(matrices[i])
#define ANY_M M(fx_rnd(3))
#define OP fx_rnd(4) /* replace, before, after, and one the game does not have */
    for (int it = 0; it < 3000; it++) {
        RUN(51b41c, 64, M(0), AT(vector), OP);
        fx.s[0] = fx_anyf(-2, 2), fx.s[1] = fx_anyf(-1, 1);
        RUN(51b598, 64, M(0), AT(vector), OP);
        RUN(51b7dc, 0, ANY_M, ANY_M, ANY_M);
        fx.s[0] = fx_anyf(-720, 720);
        RUN(51b8e4, 64, M(0), AT(vector), OP);
        RUN(51b9d8, 64, M(0), AT(vector), OP);
        RUN(51baf0, 64, M(0), ANY_M, OP);
        RUN(51bd40, 0, M(0), M(1), 0);
        porttest_real = 0x515d08; /* four arguments: the matrix is the fourth */
        fill(), watch();
        FX_ARGS(AT(points[0]), AT(points[fx_rnd(2)]), fx_rnd(41), M(2));
        FX_TEST(515d08, 0);
        fill(), watch();
        porttest_real = 0x515eac;
        FX_ARGS(AT(points[0]), AT(points[fx_rnd(2)]), fx_rnd(41), M(2));
        FX_TEST(515eac, 0);
        fx.s[0] = fx_anyf(-720, 720);
        RUN(51ec24, 64, AT(quat), AT(vector), OP);

        int any = fx_rnd(NODES);
        RUN(519c2c, 64, node_at(any), 0, 0);
        int parent = fx_rnd(NODES - 1), child = parent + 1 + fx_rnd(NODES - 1 - parent); /* no cycles */
        RUN(519d48, 64, node_at(parent), node_at(child), 0);
        fill(), watch();
        porttest_real = 0x519dc8;
        for (int i = 1; i < NODES; i++)
            if (M64(node_at(i) + 8) && fx_rnd(3) == 0) any = i;
        if (M64(node_at(any) + 8)) {
            FX_ARGS(node_at(any), 0, 0, 0);
            FX_TEST(519dc8, 64);
        }
        any = fx_rnd(NODES);
        RUN(519e14, 64, node_at(any), M(1), OP);
        RUN(519e58, 64, node_at(any), AT(vector), OP);
        fx.s[0] = fx_anyf(-720, 720);
        RUN(519e9c, 64, node_at(any), AT(vector), OP);
        RUN(519f38, 64, node_at(any), AT(vector), OP);
        RUN(519ee0, 64, node_at(any), 0, 0);
        RUN(51a4f0, 32, node_at(any), 0, 0);
        RUN(51a088, 0, AT(objects[fx_rnd(4)]), fx_rnd(5) == 0 ? 0 : node_at(any), 0);
        RUN(51a0dc, 0, AT(objects[fx_rnd(4)]), 0, 0);
        RUN(51a500, 0, node_at(1), fx_rnd(4), 0);
        RUN(51a574, 0, node_at(0), 0, 0);
        RUN(51a5bc, 64, node_at(any), 0, 0);
    }
    porttest_real = 0, porttest_rsl_active = 0;
    rt_log("porttest: rsl matrices and nodes done, %d mismatches\n", fx.failures - before);
}
