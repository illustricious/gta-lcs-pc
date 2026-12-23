/* Port tests for CCollision and CWaterLevel (engine/src/collision.rs, water.rs), run once at start-up.
 * Pure ports (change!) are fed random geometry through the port symbol, so that LCS_RS_VERIFY=1 compares them with the
 * originals. Ports that call other functions (effect!) run next to the original with fake callees (porttest_fx.h).
 * Everything is built in static arrays; game globals that are written are put back.
 * Uses the fakes of porttest_model.c for operator new, GetColModel, RegisterPointer and UnregisterPointer. */
#include "porttest_fx.h"

#define AT(p) ((uint64_t)(uintptr_t)(p))
#define W(n) ((uint32_t)c->x[n])
#define SB(n) (c->v[n].s[0]) /* the bits of s<n> */
#define VAR(slot) (M64(G_BASE + (slot))) /* address of the variable a GOT slot points at */

static float frnd(float lo, float hi) { return lo + (hi - lo) * (float)fx_rnd(1000000) / 1000000.0f; }
static uint32_t bits_of(float f) { uint32_t u; memcpy(&u, &f, 4); return u; }
static float float_of(uint32_t u) { float f; memcpy(&f, &u, 4); return f; }
static void wf(uint64_t at, float v) { MF32(at) = v; }
static void wv(uint64_t at, float x, float y, float z) { wf(at, x), wf(at + 4, y), wf(at + 8, z), wf(at + 12, 1.0f); }

/* saved game memory, put back at the end */
static struct { uint64_t at; int n, off; } saved[128];
static uint8_t saved_bytes[0x20000];
static int nsaved, saved_used;
static void keep(uint64_t at, int n) {
    if (nsaved == 128 || saved_used + n > (int)sizeof saved_bytes) { rt_log("porttest: keep overflow\n"); abort(); }
    saved[nsaved].at = at, saved[nsaved].n = n, saved[nsaved].off = saved_used;
    memcpy(saved_bytes + saved_used, (void *)(uintptr_t)at, n);
    saved_used += n, nsaved++;
}
static void put_back(void) {
    while (nsaved) {
        nsaved--;
        memcpy((void *)(uintptr_t)saved[nsaved].at, saved_bytes + saved[nsaved].off, saved[nsaved].n);
    }
    saved_used = 0;
}

/* a call through the port symbol: integer arguments, s0; returns x0 */
static uint64_t leaf(CPU *c, uint64_t entry, uint64_t x0, uint64_t x1, uint64_t x2, uint64_t x3, uint64_t x4, uint64_t x5,
                     uint64_t x6, float s0) {
    CPU t = *c;
    t.x[0] = x0, t.x[1] = x1, t.x[2] = x2, t.x[3] = x3, t.x[4] = x4, t.x[5] = x5, t.x[6] = x6;
    t.v[0].f[0] = s0;
    rt_call(&t, G_BASE + entry);
    return t.x[0];
}

/* ---- fakes ----------------------------------------------------------------------------------------------------- */

static uint64_t fake_hash; /* for the callees of CalcWaves, too many to log; watched memory */
static void mix(uint64_t v) { fake_hash = (fake_hash ^ v) * 1099511628211ull + 1; }
static uint8_t fake_ltm[0x60];
static uint8_t wave_planes[64 * 10 + 8];

/* collision: the triangle plane cache */
FAKE(3a7230, fx_note(c->x[0]); c->x[0] = M64(c->x[0] + 0x78);)                 /* CColModel::GetLinkPtr */
FAKE(3a720c, fx_note(c->x[0]); fx_note(c->x[1]); M64(c->x[0] + 0x78) = c->x[1];) /* SetLinkPtr */
FAKE(3a7154, fx_note(c->x[0]); M64(c->x[0] + 0x70) = AT(wave_planes);)          /* CalculateTrianglePlanes */
FAKE(3a69ac, fx_note(c->x[0]); M64(c->x[0] + 0x70) = 0;)                        /* RemoveTrianglePlanes */
/* water */
FAKE(51eb54, fx_note(c->x[0]);) /* RslElementDestroy */
FAKE(519f7c, fx_note(c->x[0]);) /* RslNodeDestroy */
FAKE(2e0b40, { uint32_t r = fx_next(); c->v[0].f[0] = (float)(r % 100001) / 100000.0f; }) /* base::RandomReal */
FAKE(3763c0, /* CWorld::ProcessVerticalLine */
     fx_bytes(c->x[0], 16); fx_note(SB(0)); fx_bytes(c->x[1], 16); fx_bytes(c->x[1] + 0x14, 16);
     for (int i = 3; i < 8; i++) fx_note(W(i) & 1);
     fx_note(M8(c->x[31]) & 1); fx_note(M64(c->x[31] + 8)); fx_note(M8(c->x[31] + 0x10) & 1);
     { uint32_t a = fx_next(), b = fx_next(), hit = fx_next() & 1;
       MF32(c->x[1] + 8) = (float)(a % 2000) / 10.0f - 100.0f;
       M16(c->x[1] + 0x26) = (uint16_t)b;
       c->x[0] = hit; })
FAKE(55ed1c, for (int i = 0; i < 4; i++) fx_note(i ? W(i) : c->x[0]); fx_note(W(4) & 1);) /* WaterBlock::WaterBlock */
FAKE(561664, fx_note(c->x[0]); fx_note(W(1)); fx_note(W(2)); fx_note(c->x[3]); fx_note(SB(0));) /* Noise ctor */
FAKE(55f23c, fx_note(c->x[0]); mix(1); mix(c->x[0]);)                                          /* Open */
FAKE(55f2b4, fx_note(c->x[0]); mix(2); mix(c->x[0]);)                                          /* Close */
FAKE(55f240, mix(3); mix(c->x[0]); mix(W(1)); mix(W(2));)                                      /* SetVertex */
FAKE(55f250, mix(4); mix(c->x[0]); mix(SB(0)); mix(SB(1)); mix(SB(2));)                        /* SetPosition */
FAKE(55f26c, mix(5); mix(c->x[0]); mix(SB(0)); mix(W(1));)                                     /* SetPositionComponent */
FAKE(55f280, mix(6); mix(c->x[0]); mix(SB(0)); mix(SB(1));)                                    /* SetUV */
FAKE(55f294, mix(7); mix(c->x[0]); mix(SB(0)); mix(SB(1)); mix(SB(2));)                        /* SetNormal */
FAKE(55fc68, fx_note(c->x[0]);)                                                                /* FlipBuffers */
FAKE(55f2b8, fx_note(c->x[0]); fx_bytes(c->x[1], 16); fx_bytes(c->x[2], 16);)                  /* SetBoundingBox */
FAKE(55f2d0, /* RegisterInstance: the matrix; sometimes attaches an RslMatrix that has to be destroyed */
     fx_note(c->x[0]); fx_bytes(c->x[1], 0x40); fx_note(M64(c->x[1] + 0x40)); fx_note(M64(c->x[1] + 0x48));
     { uint32_t r = fx_next(); if (r & 1) M8(c->x[1] + 0x48) |= 1; M64(c->x[1] + 0x40) = r & 2 ? 0x1234560 : 0; })
FAKE(51b400, fx_note(c->x[0]);)                                  /* RslMatrixDestroy */
FAKE(55f15c, fx_note(c->x[0]); fx_note(W(1) & 0xff);)            /* SetAlphaValue */
FAKE(55f164, fx_note(c->x[0]); fx_note(W(1));)                   /* SetColour */
FAKE(55f2cc, fx_note(c->x[0]);)                                  /* Begin */
FAKE(48a58c, fx_bytes(c->x[0], 16); fx_note(SB(0)); fx_note(SB(1)); fx_note(SB(2)); c->x[0] = fx_next() % 4 == 0;) /* IsAABoxOccluded */
FAKE(56167c, mix(8); mix(c->x[0]); mix(SB(0));)                  /* Noise::SetTimeStep */
FAKE(561678, mix(9); mix(c->x[0]); mix(SB(0));)                  /* Noise::Update */
FAKE(56166c, /* Noise::Evaluate -> x8 */
     mix(10); mix(c->x[0]); mix(SB(0)); mix(SB(1));
     for (int i = 0; i < 4; i++) MF32(c->x[8] + 4 * i) = (float)(int)(fx_next() % 2001 - 1000) / 1000.0f;)
FAKE(55fc78, mix(11); mix(c->x[0]); mix(W(1));)                  /* SetEnvMapColour */
FAKE(55fc7c, mix(12); mix(c->x[0]); mix(SB(0)); mix(SB(1)); mix(SB(2));) /* SetEnvMapFade */
FAKE(5198dc, c->x[0] = 0x1000;)                                  /* RslCameraGetCurrent */
FAKE(519660, fx_note(c->x[0]); c->x[0] = 0x2000;)                /* RslCameraGetNode */
FAKE(51a5bc, fx_note(c->x[0]); c->x[0] = AT(fake_ltm);)          /* RslNodeGetLTM */
/* drawing */
FAKE(516fdc, fx_note(c->x[0]); fx_note(W(1)); fx_note(c->x[2]); fx_note(W(3)); c->x[0] = fx_next() % 4 != 0;) /* Draw3DBegin */
FAKE(5a0538, fx_note(W(0)); fx_note(W(1)); fx_bytes(c->x[2], 16); fx_note(W(3));) /* SetShaderConstantF */
FAKE(59c554, fx_note(SB(0));)                                    /* SetZBias */
FAKE(577084, fx_note(W(0)); fx_note(W(1));)                      /* SetSamplerState */
FAKE(517334, fx_note(W(0)); fx_note(c->x[1]); fx_note(W(2));)    /* Draw3DIndexedPrimitive */
FAKE(5175fc, fx_note(W(0));)                                     /* Draw3DPrimitive */
FAKE(517314, )                                                   /* Draw3DEnd */
FAKE(4e6acc, )                                                   /* CBoat::FillBoatList */
FAKE(48bcc8, /* CParticle::AddParticle */
     fx_note(W(0)); fx_bytes(c->x[1], 16); fx_bytes(c->x[2], 16); fx_note(c->x[3]); fx_note(SB(0));
     for (int i = 4; i < 8; i++) fx_note(W(i));)

/* ---- collision geometry ---------------------------------------------------------------------------------------- */

#define NSPHERES 48
#define NBOXES 8
#define NTRIS 48
#define NVERTS 96
struct model {
    uint8_t m[0x80], spheres[NSPHERES * 0x20], boxes[NBOXES * 0x24], groups[4 * 0x24], verts[NVERTS * 6], tris[NTRIS * 8],
        planes[NTRIS * 10 + 8], lines[8 * 0x20];
};
static struct model mod_a, mod_b;

struct tri_floats { float a[3], b[3], cc[3], n[3]; };

static void cross3(const float *a, const float *b, float *o) {
    o[0] = a[1] * b[2] - a[2] * b[1], o[1] = a[2] * b[0] - a[0] * b[2], o[2] = a[0] * b[1] - a[1] * b[0];
}
static float quant(float v) { return floorf(v * 128.0f + 0.5f) / 128.0f; }

/* one triangle: vertices 3k..3k+2 of the array, triangle k, plane k */
static struct tri_floats tri_make(struct model *md, int k, float spread, float size) {
    struct tri_floats t;
    float centre[3] = { frnd(-spread, spread), frnd(-spread, spread), frnd(-spread, spread) };
    float *p[3] = { t.a, t.b, t.cc };
    int flat = fx_rnd(4) == 0 ? (int)fx_rnd(3) : -1; /* sometimes axis aligned */
    for (int v = 0; v < 3; v++) {
        for (int j = 0; j < 3; j++) p[v][j] = quant(centre[j] + (j == flat ? 0.0f : frnd(-size, size)));
        for (int j = 0; j < 3; j++) M16(AT(md->verts) + 6 * (3 * k + v) + 2 * j) = (uint16_t)(int)(p[v][j] * 128.0f);
        M16(AT(md->tris) + 8 * k + 2 * v) = (uint16_t)(6 * (3 * k + v));
    }
    M8(AT(md->tris) + 8 * k + 6) = (uint8_t)(fx_rnd(3) ? fx_rnd(40) : 7 + fx_rnd(12));
    float e1[3], e2[3];
    for (int j = 0; j < 3; j++) e1[j] = t.cc[j] - t.a[j], e2[j] = t.b[j] - t.a[j];
    cross3(e1, e2, t.n);
    float len = sqrtf(t.n[0] * t.n[0] + t.n[1] * t.n[1] + t.n[2] * t.n[2]);
    if (len > 0.0f) for (int j = 0; j < 3; j++) t.n[j] /= len;
    else t.n[0] = 0.0f, t.n[1] = 0.0f, t.n[2] = 1.0f;
    float ax = fabsf(t.n[0]), ay = fabsf(t.n[1]), az = fabsf(t.n[2]);
    int dir = ax > ay && ax > az ? (t.n[0] <= 0 ? 1 : 0) : ay > az ? (t.n[1] > 0 ? 2 : 3) : (t.n[2] > 0 ? 4 : 5);
    float d = t.n[0] * t.a[0] + t.n[1] * t.a[1] + t.n[2] * t.a[2];
    uint64_t pl = AT(md->planes) + 10 * k;
    for (int j = 0; j < 3; j++) M16(pl + 2 * j) = (uint16_t)(int)(t.n[j] * 4096.0f);
    M16(pl + 6) = (uint16_t)(int)(d * 128.0f);
    M8(pl + 8) = (uint8_t)(fx_rnd(10) == 0 ? fx_rnd(8) : dir);
    return t;
}
/* a point near the triangle: barycentric, sometimes outside it, `off` along the normal */
static void near_tri(const struct tri_floats *t, float off, float *o) {
    float u = frnd(-0.4f, 1.3f), v = frnd(-0.4f, 1.3f);
    if (u + v > 1.2f && fx_rnd(3)) u *= 0.5f, v *= 0.5f;
    if (fx_rnd(12) == 0) u = 0.0f;
    if (fx_rnd(12) == 0) v = 0.0f;
    for (int j = 0; j < 3; j++) o[j] = t->a[j] + (t->b[j] - t->a[j]) * u + (t->cc[j] - t->a[j]) * v + t->n[j] * off;
}
static void sphere_make(uint64_t at, float x, float y, float z, float r) {
    wv(at, x, y, z);
    wf(at + 0xc, r);
    M32(at + 0x10) = fx_rnd(40) | (fx_rnd(4) << 8);
}
static void box_make(uint64_t at, float spread, float size) {
    float m[3], h[3];
    for (int j = 0; j < 3; j++) m[j] = quant(frnd(-spread, spread)), h[j] = fx_rnd(20) == 0 ? 0.0f : quant(frnd(0.1f, size));
    wv(at, m[0] - h[0], m[1] - h[1], m[2] - h[2]);
    wv(at + 0x10, m[0] + h[0], m[1] + h[1], m[2] + h[2]);
    M32(at + 0x20) = fx_rnd(40) | (fx_rnd(4) << 8);
}
static void line_make(uint64_t line, const float *s, const float *e) {
    wv(line, s[0], s[1], s[2]);
    wv(line + 0x10, e[0], e[1], e[2]);
}
/* a segment that passes close to `target` */
static void line_through(uint64_t line, const float *target, float reach) {
    float s[3], e[3];
    float k = frnd(0.05f, 2.0f);
    for (int j = 0; j < 3; j++) {
        float d = frnd(-reach, reach);
        s[j] = target[j] + d, e[j] = target[j] - d * k + (fx_rnd(3) ? 0.0f : frnd(-0.3f, 0.3f));
    }
    if (fx_rnd(6) == 0) s[0] = e[0] = target[0], s[1] = e[1] = target[1]; /* vertical */
    if (fx_rnd(40) == 0) memcpy(e, s, sizeof e);
    line_make(line, s, e);
}

/* random spheres, boxes, triangles (in groups) and lines around the origin */
static void model_fill(struct model *md, int nspheres, int nboxes, int ntris, int ngroups, int nlines, float spread) {
    uint64_t m = AT(md->m);
    memset(md, 0, sizeof *md);
    wv(m, frnd(-1, 1), frnd(-1, 1), frnd(-1, 1));
    wf(m + 0xc, fx_rnd(6) ? spread * 2.0f : frnd(0.1f, spread));
    float big = fx_rnd(5) ? spread * 1.5f : frnd(0.1f, spread);
    wv(m + 0x10, -big, -big, -big);
    wv(m + 0x20, big, big, big);
    M16(m + 0x30) = (uint16_t)nspheres;
    M16(m + 0x32) = (uint16_t)nboxes;
    M16(m + 0x34) = (uint16_t)ntris;
    M8(m + 0x36) = (uint8_t)nlines;
    M8(m + 0x37) = (uint8_t)ngroups;
    M64(m + 0x40) = AT(md->spheres);
    M64(m + 0x48) = AT(md->lines);
    M64(m + 0x50) = AT(md->boxes);
    M64(m + 0x58) = AT(md->groups);
    M64(m + 0x60) = AT(md->verts);
    M64(m + 0x68) = AT(md->tris);
    M64(m + 0x70) = AT(md->planes);
    for (int i = 0; i < nspheres; i++)
        sphere_make(AT(md->spheres) + 0x20 * i, frnd(-spread, spread), frnd(-spread, spread), frnd(-spread, spread), frnd(0.05f, 1.5f));
    for (int i = 0; i < nboxes; i++) box_make(AT(md->boxes) + 0x24 * i, spread, 1.5f);
    for (int i = 0; i < ntris; i++) tri_make(md, i, spread, 2.0f);
    for (int g = 0; g < ngroups && g < 4; g++) {
        uint64_t at = AT(md->groups) + 0x24 * g;
        float h = frnd(spread * 0.5f, spread * 2.0f);
        float o = frnd(-spread * 0.5f, spread * 0.5f);
        wv(at, o - h, o - h, o - h);
        wv(at + 0x10, o + h, o + h, o + h);
        M16(at + 0x20) = (uint16_t)(g * ntris / ngroups);
        M16(at + 0x22) = (uint16_t)((g + 1) * ntris / ngroups - 1);
        if (fx_rnd(8) == 0) M16(at + 0x22) = (uint16_t)(g * ntris / ngroups) - 1; /* empty */
    }
    for (int i = 0; i < nlines; i++) {
        float t[3] = { frnd(-spread, spread), frnd(-spread, spread), frnd(-spread, spread) };
        line_through(AT(md->lines) + 0x20 * i, t, spread);
    }
}

/* rotation from three angles plus a position */
static void matrix_make(uint64_t m, float pos, int rotate) {
    memset((void *)(uintptr_t)m, 0, 0x50);
    float a = rotate ? frnd(-3.2f, 3.2f) : 0.0f, b = rotate == 1 ? frnd(-3.2f, 3.2f) : 0.0f, g = rotate == 1 ? frnd(-1.5f, 1.5f) : 0.0f;
    float ca = cosf(a), sa = sinf(a), cb = cosf(b), sb = sinf(b), cg = cosf(g), sg = sinf(g);
    wf(m + 0x00, ca * cb), wf(m + 0x04, sa * cb), wf(m + 0x08, -sb);
    wf(m + 0x10, ca * sb * sg - sa * cg), wf(m + 0x14, sa * sb * sg + ca * cg), wf(m + 0x18, cb * sg);
    wf(m + 0x20, ca * sb * cg + sa * sg), wf(m + 0x24, sa * sb * cg - ca * sg), wf(m + 0x28, cb * cg);
    wf(m + 0x30, frnd(-pos, pos)), wf(m + 0x34, frnd(-pos, pos)), wf(m + 0x38, frnd(-pos, pos));
}
static void to_world(uint64_t m, uint64_t v) {
    float x = MF32(v), y = MF32(v + 4), z = MF32(v + 8);
    for (int j = 0; j < 3; j++)
        MF32(v + 4 * j) = MF32(m + 4 * j) * x + MF32(m + 0x10 + 4 * j) * y + MF32(m + 0x20 + 4 * j) * z + MF32(m + 0x30 + 4 * j);
}

/* ---- the pure collision functions ------------------------------------------------------------------------------ */

static unsigned hits[24];

static void collision_leaves(CPU *c) {
    static uint8_t sphere[0x20], other[0x20], box[0x30], line[0x20], col[0x30], poly[0x40], point[0x10], matrix[0x50];
    static float dist;
    for (int it = 0; it < 20000; it++) {
        struct tri_floats t = tri_make(&mod_a, 0, 4.0f, fx_rnd(5) ? 3.0f : 0.2f);
        uint64_t verts = AT(mod_a.verts), tri = AT(mod_a.tris), plane = AT(mod_a.planes);
        float r = frnd(0.05f, 2.5f), p[3];
        near_tri(&t, frnd(-r, r) * (fx_rnd(4) ? 1.0f : 1.5f), p);
        sphere_make(AT(sphere), p[0], p[1], p[2], r);
        sphere_make(AT(other), p[0] + frnd(-2, 2), p[1] + frnd(-2, 2), p[2] + frnd(-2, 2), frnd(0.0f, 2.0f));
        if (fx_rnd(40) == 0) memcpy(other, sphere, 12);
        box_make(AT(box), 1.0f, 2.0f);
        near_tri(&t, 0.0f, p);
        line_through(AT(line), fx_rnd(3) ? p : (float[3]){ frnd(-2, 2), frnd(-2, 2), frnd(-2, 2) }, 4.0f);
        float limit = fx_rnd(3) ? 1.0e24f : frnd(0.0f, 1.5f);
        fx_noise(AT(col), sizeof col);

        hits[0] += leaf(c, 0x3aa970, AT(sphere), verts, tri, plane, 0, 0, 0, 0) & 1;
        dist = limit;
        hits[1] += leaf(c, 0x3abbd0, AT(sphere), verts, tri, plane, AT(col), AT(&dist), 0, 0) & 1;
        dist = limit;
        hits[2] += leaf(c, 0x3aafc4, AT(sphere), AT(other), AT(col), AT(&dist), 0, 0, 0, 0) & 1;

        /* sphere against box: inside, near and far */
        for (int j = 0; j < 3; j++) p[j] = frnd(MF32(AT(box) + 4 * j) - 2.0f, MF32(AT(box) + 0x10 + 4 * j) + 2.0f);
        if (fx_rnd(3) == 0)
            for (int j = 0; j < 3; j++) p[j] = frnd(MF32(AT(box) + 4 * j), MF32(AT(box) + 0x10 + 4 * j));
        sphere_make(AT(other), p[0], p[1], p[2], frnd(0.05f, 2.0f));
        dist = limit;
        hits[3] += leaf(c, 0x3ab0b0, AT(other), AT(box), AT(col), AT(&dist), 0, 0, 0, 0) & 1;

        float q[3];
        for (int j = 0; j < 3; j++) q[j] = frnd(MF32(AT(box) + 4 * j), MF32(AT(box) + 0x10 + 4 * j));
        static uint8_t line2[0x20];
        line_through(AT(line2), q, 5.0f);
        hits[4] += leaf(c, 0x3ab838, AT(line2), AT(box), 0, 0, 0, 0, 0, 0) & 1;
        hits[5] += leaf(c, 0x3ac304, AT(line2), AT(box), 0, 0, 0, 0, 0, 0) & 1;
        dist = fx_rnd(3) ? 1.0f : frnd(0.0f, 2.0f);
        hits[6] += leaf(c, 0x3ac380, AT(line2), AT(box), AT(col), AT(&dist), 0, 0, 0, 0) & 1;

        line_through(AT(line2), (float[3]){ p[0] + frnd(-1, 1), p[1] + frnd(-1, 1), p[2] + frnd(-1, 1) }, 5.0f);
        hits[7] += leaf(c, 0x3abaf4, AT(line2), AT(other), 0, 0, 0, 0, 0, 0) & 1;
        dist = fx_rnd(3) ? 1.0f : frnd(0.0f, 1.0f);
        hits[8] += leaf(c, 0x3ac1e0, AT(line2), AT(other), AT(col), AT(&dist), 0, 0, 0, 0) & 1;
        wv(AT(point), frnd(-4, 4), frnd(-4, 4), frnd(-4, 4));
        if (fx_rnd(8) == 0) memcpy(point, line2, 12);
        leaf(c, 0x3ac12c, AT(line2), AT(line2) + 0x10, AT(point), 0, 0, 0, 0, 0);

        hits[9] += leaf(c, 0x3ac690, AT(line), verts, tri, plane, 0, 0, 0, 0) & 1;
        dist = fx_rnd(3) ? 1.0f : frnd(0.0f, 1.0f);
        hits[10] += leaf(c, 0x3ac968, AT(line), verts, tri, plane, AT(col), AT(&dist), 0, 0) & 1;

        /* a near vertical line, then the stored polygon it produced */
        near_tri(&t, 0.0f, p);
        float s[3] = { p[0], p[1], p[2] + frnd(-0.5f, 4.0f) }, e[3] = { p[0], p[1], p[2] - frnd(-0.5f, 4.0f) };
        if (fx_rnd(6) == 0) e[0] += frnd(-0.5f, 0.5f), e[1] += frnd(-0.5f, 0.5f);
        line_make(AT(line2), s, e);
        dist = fx_rnd(3) ? 1.0f : frnd(0.0f, 1.0f);
        fx_noise(AT(poly), sizeof poly);
        unsigned hit = leaf(c, 0x3ad758, AT(line2), verts, tri, plane, AT(col), AT(&dist), fx_rnd(5) ? AT(poly) : 0, 0) & 1;
        hits[11] += hit;
        if (!hit) {
            for (int v = 0; v < 3; v++) {
                const float *src = v == 0 ? t.a : v == 1 ? t.b : t.cc;
                wv(AT(poly) + 0x10 * v, src[0], src[1], src[2]);
            }
        }
        M8(AT(poly) + 0x30) = fx_rnd(8) != 0;
        near_tri(&t, frnd(-0.2f, 2.0f), p);
        wv(AT(point), p[0], p[1], p[2]);
        hits[12] += leaf(c, 0x3ae090, AT(point), AT(col), AT(poly), 0, 0, 0, 0, p[2] - frnd(-0.5f, 5.0f)) & 1;

        if (it % 4 == 0) { /* a pill against a model's spheres */
            model_fill(&mod_b, (int)fx_rnd(5), 0, 0, 0, 0, 3.0f);
            matrix_make(AT(matrix), 5.0f, 1);
            float target[3] = { 0, 0, 0 };
            if (M16(AT(mod_b.m) + 0x30)) for (int j = 0; j < 3; j++) target[j] = MF32(AT(mod_b.spheres) + 4 * j) + frnd(-1, 1);
            line_through(AT(line2), target, 5.0f);
            to_world(AT(matrix), AT(line2));
            to_world(AT(matrix), AT(line2) + 0x10);
            hits[13] += leaf(c, 0x3ab5ac, AT(line2), AT(matrix), AT(mod_b.m), 0, 0, 0, 0, frnd(0.0f, 1.0f)) & 1;
        }
    }
    leaf(c, 0x3a66d8, 0, 0, 0, 0, 0, 0, 0, 0);
    leaf(c, 0x3a688c, 0, 0, 0, 0, 0, 0, 0, 0);
    rt_log("porttest: collision hits of 20000: sphere-tri %u/%u sphere %u box %u line-box %u/%u/%u line-sphere %u/%u "
           "line-tri %u/%u vertical %u stored %u pill %u/5000\n",
           hits[0], hits[1], hits[2], hits[3], hits[4], hits[5], hits[6], hits[7], hits[8], hits[9], hits[10], hits[11],
           hits[12], hits[13]);
}

/* ---- collision functions with callees -------------------------------------------------------------------------- */

static uint64_t links[6][3]; /* CLink: item, prev, next */

/* ms_colModelCache: used list head +0x00 tail +0x18, free list head +0x30 tail +0x48 */
static uint64_t cache_make(int nused, int nfree, const uint64_t *items) {
    uint64_t cache = VAR(0x7fada0);
    memset((void *)(uintptr_t)cache, 0, 0x60);
    memset(links, 0, sizeof links);
    int k = 0;
    for (int list = 0; list < 2; list++) {
        uint64_t head = cache + 0x30 * list, tail = head + 0x18, prev = head;
        for (int i = 0; i < (list ? nfree : nused); i++, k++) {
            links[k][0] = items[k];
            M64(prev + 0x10) = AT(links[k]);
            links[k][1] = prev;
            prev = AT(links[k]);
        }
        M64(prev + 0x10) = tail;
        M64(tail + 8) = prev;
    }
    return cache;
}
static void cache_watch(void) {
    fx_watch(VAR(0x7fada0), 0x60);
    fx_watch(AT(links), sizeof links);
}
/* a cache with both models' links in it */
static void cache_for_models(void) {
    uint64_t items[4] = { AT(mod_a.m), AT(mod_b.m), AT(mod_a.m), AT(mod_b.m) };
    cache_make(2, 2, items);
    M64(AT(mod_a.m) + 0x78) = AT(links[0]);
    M64(AT(mod_b.m) + 0x78) = AT(links[1]);
}

static void plane_cache(CPU *c) {
    keep(VAR(0x7fada0), 0x60);
    for (int it = 0; it < 4000; it++) {
        uint64_t items[6];
        for (int i = 0; i < 6; i++) items[i] = AT(fx_rnd(2) ? mod_a.m : mod_b.m);
        int nused = 1 + fx_rnd(3), nfree = fx_rnd(3);
        cache_make(nused, nfree, items);
        struct model *md = fx_rnd(2) ? &mod_a : &mod_b;
        M16(AT(mod_a.m) + 0x34) = (uint16_t)fx_rnd(3);
        M16(AT(mod_b.m) + 0x34) = (uint16_t)fx_rnd(3);
        M64(AT(mod_a.m) + 0x70) = fx_rnd(2) ? AT(mod_a.planes) : 0;
        M64(AT(mod_b.m) + 0x70) = fx_rnd(2) ? AT(mod_b.planes) : 0;
        M64(AT(md->m) + 0x78) = AT(links[fx_rnd(nused)]);
        fx_reset_ranges();
        cache_watch();
        fx_watch(AT(mod_a.m), sizeof mod_a.m);
        fx_watch(AT(mod_b.m), sizeof mod_b.m);
        FX_ARGS(AT(md->m), 0, 0, 0);
        if (it & 1) FX_TEST(3aadac, 0);
        else FX_TEST(3aaf10, 0);
    }
}

static unsigned line_hits[4];

static void model_lines(CPU *c) {
    static uint8_t matrix[0x50], line[0x20], col[0x30], stored[0x40];
    static float dist;
    keep(VAR(0x7fada0), 0x60);
    for (int it = 0; it < 6000; it++) {
        int ntris = fx_rnd(16), ngroups = fx_rnd(5);
        float spread = frnd(1.0f, 4.0f);
        model_fill(&mod_a, (int)fx_rnd(5), (int)fx_rnd(4), ntris, ngroups, 0, spread);
        cache_for_models();
        matrix_make(AT(matrix), 20.0f, it % 3 == 2 ? (int)fx_rnd(3) : 1);
        float target[3] = { frnd(-spread, spread), frnd(-spread, spread), frnd(-spread, spread) };
        unsigned what = fx_rnd(4);
        if (what == 0 && M16(AT(mod_a.m) + 0x30))
            for (int j = 0; j < 3; j++) target[j] = MF32(AT(mod_a.spheres) + 4 * j);
        if (what == 1 && M16(AT(mod_a.m) + 0x32))
            for (int j = 0; j < 3; j++) target[j] = (MF32(AT(mod_a.boxes) + 4 * j) + MF32(AT(mod_a.boxes) + 0x10 + 4 * j)) * 0.5f;
        if (what >= 2 && ntris)
            for (int j = 0; j < 3; j++) {
                int k = 3 * fx_rnd(ntris);
                target[j] = (MS16(AT(mod_a.verts) + 6 * k + 2 * j) + MS16(AT(mod_a.verts) + 6 * k + 6 + 2 * j) +
                             MS16(AT(mod_a.verts) + 6 * k + 12 + 2 * j)) / 384.0f;
            }
        line_through(AT(line), target, spread * 1.5f);
        if (it % 3 == 2) { /* a vertical probe */
            float s[3] = { target[0], target[1], target[2] + frnd(-0.5f, 6.0f) }, e[3] = { target[0], target[1], target[2] - frnd(-0.5f, 6.0f) };
            line_make(AT(line), s, e);
        }
        to_world(AT(matrix), AT(line));
        to_world(AT(matrix), AT(line) + 0x10);
        dist = fx_rnd(4) ? 1.0f : frnd(0.0f, 1.0f);
        fx_noise(AT(col), sizeof col);
        fx_noise(AT(stored), sizeof stored);
        fx_reset_ranges();
        cache_watch();
        fx_watch(AT(col), sizeof col);
        fx_watch(AT(&dist), 4);
        fx_watch(AT(stored), sizeof stored);
        fx_watch(AT(mod_a.m), sizeof mod_a.m);
        float before = dist;
        FX_ARGS(AT(line), AT(matrix), AT(mod_a.m), AT(col));
        if (it % 3 == 0) {
            fx_watch(G_BASE + 0x877520, 0x68);
            fx.x[3] = fx_rnd(3) == 0, fx.x[4] = fx_rnd(3) == 0;
            FX_TEST(3acc94, 32);
        } else if (it % 3 == 1) {
            fx_watch(G_BASE + 0x877590, 0x68);
            fx.x[4] = AT(&dist), fx.x[5] = fx_rnd(3) == 0, fx.x[6] = fx_rnd(3) == 0;
            FX_TEST(3ad210, 32);
            line_hits[1] += dist != before;
        } else {
            fx_watch(G_BASE + 0x877600, 0x40);
            fx.x[4] = AT(&dist), fx.x[5] = fx_rnd(3) == 0, fx.x[6] = fx_rnd(2), fx.x[7] = fx_rnd(4) ? AT(stored) : 0;
            FX_TEST(3adb20, 32);
            line_hits[2] += dist != before;
        }
    }
}

static uint8_t col_spheres[33 * 0x30], col_lines[16 * 0x30];
static float line_dists[16];
static unsigned model_points[4];

static void model_models(CPU *c) {
    static uint8_t mat_a[0x50], mat_b[0x50];
    keep(VAR(0x7fada0), 0x60);
    keep(VAR(0x7fae28), 1); /* gEarlyOutPolyBoxTest */
    for (int it = 0; it < 1500; it++) {
        float spread = frnd(0.5f, 3.0f);
        int many = fx_rnd(20) == 0;
        model_fill(&mod_a, many ? 40 : (int)fx_rnd(6), 0, 0, 0, (int)fx_rnd(5), many ? 0.3f : spread);
        model_fill(&mod_b, many ? 12 : (int)fx_rnd(5), (int)fx_rnd(4), (int)fx_rnd(20), (int)fx_rnd(5), 0, many ? 0.3f : spread);
        cache_for_models();
        matrix_make(AT(mat_a), 0.5f, fx_rnd(8) != 0);
        matrix_make(AT(mat_b), 0.5f, fx_rnd(8) != 0);
        for (int j = 0; j < 3; j++) { /* close to each other, sometimes apart */
            float o = frnd(-20.0f, 20.0f);
            MF32(AT(mat_a) + 0x30 + 4 * j) += o;
            MF32(AT(mat_b) + 0x30 + 4 * j) += o + (fx_rnd(12) ? 0.0f : frnd(-20.0f, 20.0f));
        }
        M8(VAR(0x7fae28)) = fx_rnd(2);
        fx_noise(AT(col_spheres), sizeof col_spheres);
        fx_noise(AT(col_lines), sizeof col_lines);
        for (int i = 0; i < 16; i++) line_dists[i] = fx_rnd(3) ? 1.0f : frnd(0.0f, 1.2f);
        fx_reset_ranges();
        cache_watch();
        fx_watch(AT(col_spheres), sizeof col_spheres);
        fx_watch(AT(col_lines), sizeof col_lines);
        fx_watch(AT(line_dists), sizeof line_dists);
        fx_watch(G_BASE + 0x877650, 0x879768 - 0x877650); /* the function's statics */
        FX_ARGS(AT(mat_a), AT(mod_a.m), AT(mat_b), AT(mod_b.m));
        fx.x[4] = AT(col_spheres), fx.x[5] = AT(col_lines), fx.x[6] = AT(line_dists);
        FX_TEST(3ae3cc, 32);
        CPU t = *c;
        for (int i = 0; i < 8; i++) t.x[i] = fx.x[i];
        for (int i = 0; i < 16; i++) model_points[1] += line_dists[i] != 1.0f;
        fx.n = 0;
        fx.on = 1;
        extern void G_3ae3cc(CPU *);
        G_3ae3cc(&t); /* once more for the coverage count */
        fx.on = 0;
        model_points[0] += (uint32_t)t.x[0] != 0;
        model_points[2] += (uint32_t)t.x[0] >= 32;
    }
}

/* ---- water ----------------------------------------------------------------------------------------------------- */

static uint8_t inst[0x5040], elements[2][0x20], textures[3][0x80];
static float levels[128];

static void inst_make(void) {
    memset(inst, 0, sizeof inst);
    M32(AT(inst)) = 100;
    M64(AT(inst) + 8) = AT(levels);
    M64(AT(inst) + 0x10) = AT(levels);
    for (int i = 0; i < 128 * 128; i++) inst[0x1018 + i] = fx_rnd(3) ? (uint8_t)fx_rnd(128) : 0x80;
    for (int i = 0; i < 128; i++) levels[i] = frnd(-5.0f, 20.0f);
    for (int i = 0; i < 2; i++) {
        M64(AT(elements[i]) + 8) = 0x5000 + 0x100 * i + fx_rnd(16);
        M64(AT(inst) + 0x5018 + 8 * i) = AT(elements[i]);
    }
}
static void weather(void) {
    M32(VAR(0x7f9208)) = fx_rnd(2) ? fx_rnd(1u << 30) : fx_rnd(5000);
    MF32(VAR(0x7fc810)) = fx_anyf(0.0f, 2.0f);
    /* CCullZones::CamNoRain and PlayerNoRain: bit 3 of the camera's and the player's zone flags, set 1 time in 5 */
    M32(VAR(0x7fc8c0)) = fx_rnd(5) == 0 ? 8 : 0;
    M32(VAR(0x7fc8b8)) = fx_rnd(5) == 0 ? 8 : 0;
}

static void water_queries(CPU *c) {
    static float out[4];
    static uint8_t pos[0x10];
    uint64_t lists = VAR(0x7fcde8);
    keep(VAR(0x7fcdd8), 8), keep(VAR(0x7fcde0), 8), keep(lists, 16);
    keep(VAR(0x7fce10), 4), keep(VAR(0x7fce18), 1);
    for (int it = 0; it < 4000; it++) {
        if (it % 500 == 0) inst_make();
        weather();
        float x = fx_anyf(-2040.0f, 2040.0f), y = fx_anyf(-2040.0f, 2040.0f), z = fx_anyf(-10.0f, 30.0f);
        CPU t = *c; /* GetWaterLevel */
        t.x[0] = AT(out), t.x[1] = fx_rnd(2);
        t.v[0].f[0] = x, t.v[1].f[0] = y, t.v[2].f[0] = z;
        rt_call(&t, G_BASE + 0x4fd6ec);
        t = *c;
        t.x[0] = AT(out), t.v[0].f[0] = x, t.v[1].f[0] = y, t.v[2].f[0] = z;
        uint64_t keep_inst = M64(VAR(0x7fcdb0));
        if (it % 100 == 7) M64(VAR(0x7fcdb0)) = 0; /* NoWaves copes with no water at all */
        rt_call(&t, G_BASE + 0x4fd830);
        M64(VAR(0x7fcdb0)) = keep_inst;
        leaf(c, 0x4fd8b0, fx_rnd(65536), fx_rnd(65536), 0, 0, 0, 0, 0, 0);
        t = *c;
        t.x[8] = AT(out), t.v[0].f[0] = x, t.v[1].f[0] = y;
        rt_call(&t, G_BASE + 0x4fd93c);
        t = *c;
        t.v[0].f[0] = fx_anyf(-2300.0f, 2300.0f), t.v[1].f[0] = fx_anyf(-2300.0f, 2300.0f);
        rt_call(&t, G_BASE + 0x50118c);
        wv(AT(pos), fx_anyf(-2600.0f, 2600.0f), fx_anyf(-2600.0f, 2600.0f), 0.0f);
        leaf(c, 0x4ff0ac, AT(pos), fx_rnd(3) ? fx_rnd(60) : fx_rnd(200) - 100, 0, 0, 0, 0, 0, 0);
        M32(VAR(0x7fce10)) = fx_rnd(100) - 10;
        M8(VAR(0x7fce18)) = fx_rnd(3) == 0;
        leaf(c, 0x4fde94, 0, 0, 0, 0, 0, 0, 0, 0);
        leaf(c, 0x500c90, 0, 0, 0, 0, 0, 0, 0, 0);
        M64(VAR(0x7fcdd8)) = fx_rnd(100), M64(VAR(0x7fcde0)) = fx_rnd(100), M64(lists + 8) = fx_rnd(100);
        leaf(c, 0x4fd158, fx_rnd(8), 0, 0, 0, 0, 0, 0, 0);
    }
    leaf(c, 0x4ff114, 0, 0, 0, 0, 0, 0, 0, 0);
    leaf(c, 0x501084, 0, 0, 0, 0, 0, 0, 0, 0);
}

static void water_world(CPU *c) {
    static float out;
    static uint16_t surface;
    static uint8_t pos[0x10];
    uint64_t globals[3] = { VAR(0x7fcdf0), VAR(0x7fce00), VAR(0x7fce08) };
    keep(globals[0], 8), keep(globals[1], 8), keep(globals[2], 32);
    keep(G_BASE + 0x9ca9a0, 24);
    for (int it = 0; it < 1500; it++) {
        wv(AT(pos), fx_anyf(-2600.0f, 2600.0f), fx_anyf(-2600.0f, 2600.0f), fx_anyf(-50.0f, 50.0f));
        out = 0, surface = 0;
        fx_reset_ranges();
        fx_watch(AT(&out), 4);
        fx_watch(AT(&surface), 2);
        FX_ARGS(AT(pos), AT(&out), fx_rnd(3) ? AT(&surface) : 0, 0);
        fx.s[0] = fx_anyf(0.0f, 100.0f);
        if (it & 1) FX_TEST(4feeb0, 32);
        else FX_TEST(4fef84, 32);
    }
    for (int it = 0; it < 300; it++) {
        inst_make();
        for (int i = 0; i < 3; i++) {
            M32(AT(textures[i]) + 0x60) = 100;
            M64(AT(textures[i]) + 0x68) = 0;
            M64(G_BASE + 0x9ca9a0 + 8 * i) = fx_rnd(2) ? AT(textures[i]) : 0;
        }
        fx_reset_ranges();
        fx_watch(G_BASE + 0x9ca9a0, 24);
        fx_watch(AT(textures), sizeof textures);
        fx_watch(globals[0], 8), fx_watch(globals[1], 8), fx_watch(globals[2], 32);
        FX_ARGS(0, 0, 0, 0);
        if (it % 3 == 0) FX_TEST(4fd5f4, 0);
        else if (it % 3 == 1) FX_TEST(4fd680, 0);
        else if (it < 30) FX_TEST(4fd188, 0);
        fx_reset_ranges();
        FX_TEST(4fd6cc, -32);
    }
}

/* CWaterLevel::Write with a real chunk writer */
static void writer_make(uint64_t writer, uint64_t state) {
    memset((void *)(uintptr_t)state, 0, 0x80);
    M64(writer) = state;
    M64(state + 8) = state + 0x10;
    M64(state + 0x20) = state + 0x28;
}
static void keys(uint64_t node, uint64_t *out, int *n) {
    if (!node || *n >= 16) return;
    keys(M64(node), out, n);
    out[(*n)++] = M64(node + 0x20);
    keys(M64(node + 8), out, n);
}
static void water_write(CPU *c) {
    extern void G_501330_orig(CPU *), G_501330(CPU *);
    static uint8_t state[2][0x80];
    static uint64_t writer[2];
    for (int it = 0; it < 20; it++) {
        inst_make();
        M32(AT(inst)) = 1 + fx_rnd(128);
        M64(AT(inst) + 0x5018 + 8) = 0; /* SaveResource needs a real element */
        struct result { uint64_t total, count[2], keys1[16], keys2[16]; int n1, n2; } r[2];
        memset(r, 0, sizeof r);
        for (int run = 0; run < 2; run++) {
            CPU t = *c;
            uint64_t s = AT(state[run]);
            writer_make(AT(&writer[run]), s);
            t.x[0] = AT(&writer[run]);
            fx.n = 0;
            (run ? G_501330 : G_501330_orig)(&t);
            r[run].total = M32(s);
            r[run].count[0] = M64(s + 0x18);
            r[run].count[1] = M64(s + 0x30);
            keys(M64(s + 0x10), r[run].keys1, &r[run].n1);
            keys(M64(s + 0x28), r[run].keys2, &r[run].n2);
        }
        if (memcmp(&r[0], &r[1], sizeof r[0]) && fx.failures++ < 20) rt_log("porttest: MISMATCH CWaterLevel::Write\n");
    }
}

static uint8_t fake_vtable[0x40];

static void water_render(CPU *c) {
    /* globals the functions read */
    static const uint32_t dv[] = { 0x7fce58, 0x7fce60, 0x7fcea0, 0x7fcea8, 0x7fce90, 0x7fce68, 0x7fcf10 };
    static const uint32_t tunables[] = { 0x7fceb0, 0x7fceb8, 0x7fcec0, 0x7fcec8, 0x7fced0, 0x7fced8, 0x7fcee0, 0x7fcee8,
                                         0x7fcef0, 0x7fcef8, 0x7fcf00 };
    uint64_t view = VAR(0x7f9750), layers = VAR(0x7fce88), waves_done = VAR(0x7fce50), env_off = VAR(0x7fce98);
    uint64_t wavy = VAR(0x7fcdf0), noise = VAR(0x7fce00), models = VAR(0x7fce08), step = VAR(0x7f91e8);
    uint64_t vertices = VAR(0x7fa330), vertex_count = VAR(0x7fba98), index_count = VAR(0x7fba90);
    for (int i = 0; i < 7; i++) keep(VAR(dv[i]) + 0x3d, 1);
    for (int i = 0; i < 11; i++) keep(VAR(tunables[i]), 4);
    keep(VAR(0x7fce48) + 0x4c, 4);
    keep(vertices, 540 * 32); /* TempVertexBuffer holds 512; the overflow cases reach the shader object behind it */
    keep(view, 12), keep(layers, 1), keep(waves_done, 1), keep(env_off, 1);
    keep(wavy, 8), keep(noise, 8), keep(models, 32), keep(step, 4);
    keep(vertex_count, 4), keep(index_count, 4), keep(G_BASE + 0x9cab6c, 16);
    keep(VAR(0x7fce10), 4), keep(VAR(0x7fce18), 1);
    keep(VAR(0x7fcdc0), 8), keep(VAR(0x7fcdd0), 8);
    keep(G_BASE + 0x9ca538, 8); /* gShader_Water: give it a vtable whose Set does nothing */
    keep(G_BASE + 0xbf3398, 8), keep(G_BASE + 0xbf32b8, 4);
    M64(AT(fake_vtable) + 0x18) = G_BASE + 0x501084;
    M64(G_BASE + 0x9ca538) = AT(fake_vtable);
    M64(VAR(0x7fcdc0)) = 0, M64(VAR(0x7fcdd0)) = 0; /* no textures */

    static uint8_t rgba[4];
    for (int it = 0; it < 2000; it++) { /* flat squares and wavy sectors */
        weather();
        for (int i = 0; i < 7; i++) M8(VAR(dv[i]) + 0x3d) = fx_rnd(4) != 0;
        for (int i = 0; i < 3; i++) MF32(view + 4 * i) = frnd(-500.0f, 500.0f);
        M8(layers) = fx_rnd(10);
        M8(waves_done) = fx_rnd(8) != 0;
        M8(env_off) = 1;
        M32(VAR(0x7fce10)) = fx_rnd(100), M8(VAR(0x7fce18)) = fx_rnd(2);
        M64(wavy) = 0x7000 + fx_rnd(16);
        M64(noise) = 0x8000 + fx_rnd(16);
        for (int i = 0; i < 4; i++) M64(models + 8 * i) = 0x9000 + 0x100 * i + fx_rnd(16);
        fx_noise(AT(rgba), 4);
        fx_reset_ranges();
        fx_watch(env_off, 1);
        fx_watch(waves_done, 1);
        fx_watch(VAR(0x7fce10), 4), fx_watch(VAR(0x7fce18), 1);
        fx_watch(AT(&fake_hash), 8);
        FX_ARGS(AT(rgba), fx_rnd(4) == 0, 0, 0);
        for (int i = 0; i < 3; i++) fx.s[i] = fx_anyf(-2000.0f, 2000.0f);
        switch (it % 5) {
        case 0: FX_TEST(4fe8fc, 0); break;
        case 1: FX_TEST(4fe9f0, 0); break;
        case 2: FX_TEST(4fff5c, 0); break;
        case 3: FX_TEST(500050, 0); break;
        default: FX_TEST(4ffcf4, 0); break;
        }
    }
    for (int it = 0; it < 100; it++) { /* the wave mesh */
        weather();
        for (int i = 0; i < 11; i++) MF32(VAR(tunables[i])) = frnd(0.05f, 3.0f);
        MF32(step) = frnd(0.1f, 3.0f);
        MF32(G_BASE + 0x9cab6c) = frnd(-1.0f, 1.0f), MF32(G_BASE + 0x9cab70) = frnd(-1.0f, 1.0f);
        MF32(AT(fake_ltm) + 0x20) = frnd(-1.0f, 1.0f), MF32(AT(fake_ltm) + 0x24) = frnd(-1.0f, 1.0f);
        M64(wavy) = 0x7000 + fx_rnd(16);
        M64(noise) = 0x8000 + fx_rnd(16);
        fx_reset_ranges();
        fx_watch(AT(&fake_hash), 8);
        FX_ARGS(0, 0, 0, 0);
        FX_TEST(50072c, 0);
    }
    /* wake strips and the two buffer flushes */
    static uint8_t in[0x40];
    for (int it = 0; it < 1500; it++) {
        weather();
        for (int i = 5; i < 7; i++) M8(VAR(dv[i]) + 0x3d) = fx_rnd(5) != 0;
        MF32(VAR(0x7fce48) + 0x4c) = frnd(-1.0f, 1.0f);
        MF32(G_BASE + 0x9cab74) = frnd(-2.0f, 2.0f), MF32(G_BASE + 0x9cab78) = frnd(-2.0f, 2.0f);
        unsigned stored = fx_rnd(4) == 0 ? 495 + fx_rnd(16) : fx_rnd(3) == 0 ? 0 : fx_rnd(490);
        M32(vertex_count) = stored, M32(index_count) = fx_rnd(600);
        for (int i = 0; i < 8; i++) wf(AT(in) + 4 * i, fx_anyf(-2000.0f, 2000.0f));
        wf(AT(in) + 0x20, fx_anyf(-50.0f, 600.0f)), wf(AT(in) + 0x24, fx_anyf(-50.0f, 600.0f));
        wf(AT(in) + 0x28, fx_anyf(-5.0f, 20.0f));
        fx_reset_ranges();
        fx_watch(vertices, 540 * 32);
        fx_watch(vertex_count, 4), fx_watch(index_count, 4);
        fx_watch(G_BASE + 0xbf3398, 8), fx_watch(G_BASE + 0xbf32b8, 4);
        FX_ARGS(AT(in), AT(in) + 8, AT(in) + 0x10, AT(in) + 0x18);
        fx.x[4] = AT(in) + 0x20, fx.x[5] = AT(in) + 0x24, fx.x[6] = AT(in) + 0x28;
        if (it % 3 == 0) FX_TEST(500d10, 0);
        else if (it % 3 == 1) FX_TEST(4feae4, 0);
        else FX_TEST(501088, 0);
    }
}

static uint8_t boats[4][0x600], infos[8][0x40], cols[8][0x40], ferry[0x1000], ferries[2][0x40];
static uint64_t info_table[8];

static void water_wakes(CPU *c) {
    uint64_t layers = VAR(0x7fce88), lifetime = VAR(0x7fcc00), interval = VAR(0x7fcbf8), list = VAR(0x7fcc08);
    uint64_t infos_var = VAR(0x7f8fb0), ferry_var = VAR(0x7fb4c0);
    uint64_t vertices = VAR(0x7fa330), vertex_count = VAR(0x7fba98), index_count = VAR(0x7fba90);
    keep(layers, 1), keep(lifetime, 4), keep(interval, 4), keep(list, 32), keep(infos_var, 8), keep(ferry_var, 8);
    keep(vertex_count, 4), keep(index_count, 4), keep(VAR(0x7fcf10) + 0x3d, 1);
    keep(vertices, 540 * 32);
    keep(VAR(0x7fcdc0), 8), keep(VAR(0x7fcdd0), 8);
    M64(VAR(0x7fcdc0)) = 0, M64(VAR(0x7fcdd0)) = 0;
    for (int i = 0; i < 8; i++) {
        info_table[i] = AT(infos[i]);
        M64(AT(infos[i]) + 0x30) = AT(cols[i]);
    }
    for (int it = 0; it < 400; it++) {
        weather();
        M8(layers) = fx_rnd(3) ? 4 * fx_rnd(2) + (fx_rnd(2) ? 0 : 0) : fx_rnd(8);
        M8(VAR(0x7fcf10) + 0x3d) = fx_rnd(5) != 0;
        float life = frnd(100.0f, 3000.0f);
        MF32(lifetime) = life, MF32(interval) = frnd(20.0f, 900.0f);
        M64(infos_var) = AT(info_table);
        for (int i = 0; i < 8; i++) wf(AT(cols[i]) + 0x20, frnd(0.5f, 6.0f));
        for (int k = 0; k < 4; k++) {
            uint64_t b = AT(boats[k]);
            int n = fx_rnd(20);
            wf(b + 0x20, frnd(-1.0f, 1.0f)), wf(b + 0x24, frnd(-1.0f, 1.0f));
            M16(b + 0x7c) = (uint16_t)fx_rnd(8);
            M16(b + 0x486) = (uint16_t)n;
            float x = frnd(-500.0f, 500.0f), y = frnd(-500.0f, 500.0f);
            for (int i = 1; i <= 21; i++) {
                float far = fx_rnd(6) == 0 ? 20.0f : 6.0f;
                wf(b + 0x480 + 8 * i, x), wf(b + 0x484 + 8 * i, y);
                x += frnd(-far, far), y += frnd(-far, far);
                wf(b + 0x588 + 4 * i, frnd(-100.0f, life * 1.2f));
            }
            M64(list + 8 * k) = fx_rnd(5) ? b : 0;
        }
        M64(ferry_var) = AT(ferry);
        for (int f = 0; f < 2; f++) {
            uint64_t e = AT(ferries[f]);
            wf(e + 0x20, frnd(-1.0f, 1.0f)), wf(e + 0x24, frnd(-1.0f, 1.0f));
            M64(AT(ferry) + 0x18 + 8 * f) = fx_rnd(5) ? e : 0;
        }
        for (int i = 0x30; i < 0x800; i += 4) wf(AT(ferry) + i, frnd(-12.0f, 12.0f));
        for (int f = 0; f < 2; f++) {
            M16(AT(ferry) + 0x2a + 2 * f) = (uint16_t)fx_rnd(20);
            for (int i = 0; i < 20; i++) wf(AT(ferry) + 0x430 + 0x100 * f + 4 * i, fx_anyf(0.0f, 2000.0f));
        }
        M32(vertex_count) = fx_rnd(4) == 0 ? 480 + fx_rnd(20) : 0, M32(index_count) = fx_rnd(600);
        fx_reset_ranges();
        fx_watch(vertices, 540 * 32);
        fx_watch(vertex_count, 4), fx_watch(index_count, 4);
        fx_watch(G_BASE + 0xbf3398, 8), fx_watch(G_BASE + 0xbf32b8, 4);
        FX_ARGS(0, 0, 0, 0);
        if (it & 1) FX_TEST(500144, 0);
        else FX_TEST(50045c, 0);
    }
}

static void water_birds(CPU *c) {
    uint64_t camera = VAR(0x7f9190), hours = VAR(0x7f9770), weather_type = VAR(0x7fa6e8), time = VAR(0x7f9208);
    uint64_t cosines = VAR(0x7f96b8), sines = VAR(0x7f96b0);
    keep(camera + 0x30, 16), keep(hours, 1), keep(weather_type, 2), keep(G_BASE + 0x9cab7c, 0x24);
    keep(G_BASE + 0x80ee8c, 4), keep(cosines, 0x1000), keep(sines, 0x1000);
    for (int i = 0; i < 1024; i++) MF32(cosines + 4 * i) = frnd(-1.0f, 1.0f), MF32(sines + 4 * i) = frnd(-1.0f, 1.0f);
    unsigned birds = 0;
    for (int it = 0; it < 1000; it++) {
        for (int i = 0; i < 4; i++) wf(camera + 0x30 + 4 * i, frnd(-500.0f, 500.0f));
        M8(hours) = fx_rnd(24);
        M16(weather_type) = fx_rnd(3) ? (fx_rnd(2) ? 4 : 0) : fx_rnd(8);
        uint32_t now = 100000 + fx_rnd(100000);
        M32(time) = now;
        for (int i = 0; i < 3; i++) wf(G_BASE + 0x9cab7c + 4 * i, MF32(camera + 0x30 + 4 * i) + (fx_rnd(4) ? 0.0f : frnd(-2.0f, 2.0f)));
        M32(G_BASE + 0x9cab98) = now - (fx_rnd(4) ? 5001 + fx_rnd(9000) : fx_rnd(5002));
        M32(G_BASE + 0x9cab9c) = now - (fx_rnd(4) ? 1001 + fx_rnd(9000) : fx_rnd(1002));
        M8(G_BASE + 0x9cab88) = it > 3, M8(G_BASE + 0x9cab90) = it > 3; /* also the first initialisation */
        M32(G_BASE + 0x80ee8c) = fx_rnd(1u << 30) + 1;
        fx_reset_ranges();
        fx_watch(G_BASE + 0x9cab7c, 0x24);
        fx_watch(G_BASE + 0x80ee8c, 4);
        FX_ARGS(0, 0, 0, 0);
        uint32_t before = M32(G_BASE + 0x9cab9c);
        FX_TEST(4fec14, 0);
        birds += M32(G_BASE + 0x9cab9c) != before;
    }
    rt_log("porttest: collision/water coverage: models hit %u (lines %u, full %u), line/probe hits %u/%u, birds %u\n",
           model_points[0], model_points[1], model_points[2], line_hits[1], line_hits[2], birds);
}

void porttest_collision(CPU *c) {
    int failures = fx.failures;
    collision_leaves(c);
    plane_cache(c);
    model_lines(c);
    model_models(c);
    put_back();

    keep(VAR(0x7fcdb0), 8), keep(VAR(0x7f9208), 4), keep(VAR(0x7fc810), 4);
    M64(VAR(0x7fcdb0)) = AT(inst);
    inst_make();
    water_queries(c);
    water_world(c);
    water_write(c);
    water_render(c);
    water_wakes(c);
    water_birds(c);
    put_back();
    rt_log("porttest: collision done, %d mismatches\n", fx.failures - failures);
}
