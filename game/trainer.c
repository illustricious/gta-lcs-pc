/* Trainer menu (F10), enabled with trainer=1 in lcs.ini (the installer has a checkbox for it).
 *
 * Time, teleport to a place, spawn a vehicle and change the player's character, all by calling the game's own functions
 * (CClock::SetGameClock, CPed::Teleport, VehicleCheat, CStreaming::RequestModel + CPed::SetModelIndex). The menu is
 * drawn over the game with the same 2D helpers as the host menu (frontend.c). The game keeps running while it is open;
 * all keys go to the menu, not to the game. Actions are queued by the key handler and run on the game thread, from
 * tweaks_apply(). */
#include "rt.h"
#include "platform.h"
#include "tweaks.h"
#include "trainer.h"
#include <SDL3/SDL.h>
#include <stdio.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include "trainer_data.h"

#define G_BASE 0x200000000ull
#define ARRAY_LEN(a) ((int)(sizeof(a) / sizeof((a)[0])))

/* libGame 2.4.379 */
#define FN_SET_GAME_CLOCK 0x32e93c      /* CClock::SetGameClock(hour, minute) */
#define FN_PED_TELEPORT 0x4324e8        /* CPed::Teleport(CPed *, CVector *) */
#define FN_FIND_PLAYER_PED 0x354150
#define FN_FIND_PLAYER_VEHICLE 0x354114
#define FN_SPAWN_IN_MODEL 0x3de22c      /* SpawnInModel(int model, CVector *pos) */
#define FN_FIND_GROUND_Z 0x37ba70       /* CWorld::FindGroundZFor3DCoord(x, y, z, bool *found) */
#define FN_REQUEST_MODEL 0x4aa318       /* CStreaming::RequestModel(id, flags) */
#define FN_LOAD_ALL_MODELS 0x4aacc0     /* CStreaming::LoadAllRequestedModels(bool) */
#define FN_PED_SET_MODEL 0x41a4c8       /* CPed::SetModelIndex(id) */

enum { P_ROOT, P_TIME, P_TELEPORT, P_VEHICLE, P_CHARACTER, P_COUNT };
enum { A_NONE, A_TIME, A_TELEPORT, A_VEHICLE, A_CHARACTER };

static int open_, changed_;
static int page, sel[P_COUNT], top[P_COUNT];
static int hour = 12, minute = 0;
static struct { int type, a, b; float x, y; } pending;
static char status[64];
static unsigned status_until;

static const char *root_items[] = {"TIME", "TELEPORT", "SPAWN VEHICLE", "CHARACTER", "CLOSE"};
static const char *time_items[] = {"HOUR", "MINUTE", "SET THIS TIME", "MORNING   06:00", "NOON   12:00", "EVENING   18:00", "NIGHT   00:00"};

static int count_of(int p) {
    switch (p) {
    case P_ROOT: return ARRAY_LEN(root_items);
    case P_TIME: return ARRAY_LEN(time_items);
    case P_TELEPORT: return ARRAY_LEN(trainer_places);
    case P_VEHICLE: return ARRAY_LEN(trainer_cars);
    default: return ARRAY_LEN(trainer_peds);
    }
}

static void say(const char *s) {
    snprintf(status, sizeof status, "%s", s);
    status_until = plat.frames + 360;
}

int trainer_is_open(void) { return open_; }
int trainer_take_changed(void) { int c = changed_; changed_ = 0; return c; }

static void queue(int type, int a, int b, float x, float y) {
    pending.type = type; pending.a = a; pending.b = b; pending.x = x; pending.y = y;
}

static void activate(void) {
    int i = sel[page];
    switch (page) {
    case P_ROOT:
        if (i == 4) { open_ = 0; changed_ = 1; }
        else { page = P_TIME + i; }
        break;
    case P_TIME:
        if (i == 2) queue(A_TIME, hour, minute, 0, 0);
        else if (i >= 3) queue(A_TIME, (int[]){6, 12, 18, 0}[i - 3], 0, 0, 0);
        break;
    case P_TELEPORT: queue(A_TELEPORT, 0, 0, trainer_places[i].x, trainer_places[i].y); break;
    case P_VEHICLE: queue(A_VEHICLE, trainer_cars[i].id, 0, 0, 0); break;
    case P_CHARACTER: queue(A_CHARACTER, trainer_peds[i].id, 0, 0, 0); break;
    }
}

static void adjust(int dir) {
    if (page != P_TIME) return;
    if (sel[P_TIME] == 0) hour = (hour + dir + 24) % 24;
    else if (sel[P_TIME] == 1) minute = (minute + 5 * dir + 60) % 60;
}

int trainer_key(int scancode, int down) {
    if (!tweaks_trainer()) return 0;
    if (scancode == SDL_SCANCODE_F10) {
        if (down) {
            if (open_) open_ = 0;
            else if (!plat.in_ui && !plat.loading_visible) open_ = 1;
            changed_ = 1;
        }
        return 1;
    }
    if (!open_) return 0;
    if (!down) return 1;
    int n = count_of(page);
    switch (scancode) {
    case SDL_SCANCODE_UP: sel[page] = (sel[page] + n - 1) % n; break;
    case SDL_SCANCODE_DOWN: sel[page] = (sel[page] + 1) % n; break;
    case SDL_SCANCODE_PAGEUP: sel[page] = sel[page] - 8 < 0 ? 0 : sel[page] - 8; break;
    case SDL_SCANCODE_PAGEDOWN: sel[page] = sel[page] + 8 >= n ? n - 1 : sel[page] + 8; break;
    case SDL_SCANCODE_LEFT: adjust(-1); break;
    case SDL_SCANCODE_RIGHT: adjust(1); break;
    case SDL_SCANCODE_RETURN: case SDL_SCANCODE_KP_ENTER: activate(); break;
    case SDL_SCANCODE_BACKSPACE: case SDL_SCANCODE_ESCAPE:
        if (page == P_ROOT) { open_ = 0; changed_ = 1; } else page = P_ROOT;
        break;
    default: break;
    }
    return 1;
}

/* gamepad: the D-pad moves, A selects, B goes back (only while the menu is open) */
int trainer_button(int up, int down_, int left, int right, int a, int b, int pressed) {
    if (!open_ || !pressed) return open_;
    if (up) trainer_key(SDL_SCANCODE_UP, 1);
    else if (down_) trainer_key(SDL_SCANCODE_DOWN, 1);
    else if (left) trainer_key(SDL_SCANCODE_LEFT, 1);
    else if (right) trainer_key(SDL_SCANCODE_RIGHT, 1);
    else if (a) trainer_key(SDL_SCANCODE_RETURN, 1);
    else if (b) trainer_key(SDL_SCANCODE_BACKSPACE, 1);
    return 1;
}

/* ---------------------------------------------------------------- actions (game thread) */

static uint64_t player_ped(CPU *c) {
    CPU keep = *c;
    uint64_t p = rt_invoke(c, G_BASE + FN_FIND_PLAYER_PED, 0);
    *c = keep;
    return p;
}

static void teleport(CPU *c, float x, float y) {
    uint64_t ped = player_ped(c);
    if (!ped) return;
    CPU keep = *c;
    if (rt_invoke(c, G_BASE + FN_FIND_PLAYER_VEHICLE, 0)) { *c = keep; say("GET OUT OF THE VEHICLE FIRST"); return; }
    *c = keep;
    static unsigned char found; static float pos[3];
    c->v[0].f[0] = x; c->v[1].f[0] = y; c->v[2].f[0] = 400.0f; c->x[0] = (uint64_t)&found; found = 0;
    rt_call(c, G_BASE + FN_FIND_GROUND_Z);
    float z = c->v[0].f[0];
    *c = keep;
    pos[0] = x; pos[1] = y; pos[2] = found ? z + 2.0f : 80.0f; /* no collision loaded there yet: drop in from above */
    c->x[0] = ped; c->x[1] = (uint64_t)pos;
    rt_call(c, G_BASE + FN_PED_TELEPORT);
    *c = keep;
    say(found ? "TELEPORTED" : "TELEPORTED (FALLING IN)");
}

/* Vehicles in the pool, by slot (CPools: pool at *(G + 0x7f9720); entries 0x7b0 bytes, a sign bit in the flag byte = free). */
static unsigned char pool_used[1024];
static int pool_scan(unsigned char *used) {
    uint64_t pool = M64(M64(G_BASE + 0x7f9720));
    if (!pool) return 0;
    unsigned n = M32(pool + 0x10);
    for (unsigned i = 0; i < n && i < sizeof pool_used; i++) used[i] = MS8(M64(pool + 8) + i) >= 0;
    return (int)n;
}

static uint64_t last_spawned;
static void spawn_vehicle(CPU *c, int model) {
    uint64_t ped = player_ped(c);
    if (!ped) return;
    memset(pool_used, 0, sizeof pool_used);
    pool_scan(pool_used);
    CPU keep = *c;
    /* SpawnInModel (the game's own debug spawn): loads the model, makes the vehicle, drops it on the ground at pos
     * (a z below -100 means "find the ground") and adds it to the world. Six units in front of the player. */
    static float pos[3];
    pos[0] = MF32(ped + 0x40) + MF32(ped + 0x20) * 6.0f;
    pos[1] = MF32(ped + 0x44) + MF32(ped + 0x24) * 6.0f;
    pos[2] = -1000.0f;
    rt_invoke(c, G_BASE + FN_SPAWN_IN_MODEL, 2, (uint64_t)model, (uint64_t)pos);
    *c = keep;
    /* say where it ended up */
    static unsigned char after[1024];
    memset(after, 0, sizeof after);
    int n = pool_scan(after);
    uint64_t pool = M64(M64(G_BASE + 0x7f9720));
    for (int i = 0; i < n && i < (int)sizeof after; i++) {
        if (!after[i] || pool_used[i]) continue;
        uint64_t v = M64(pool) + 0x7b0ull * (unsigned)i;
        float dx = MF32(v + 0x40) - MF32(ped + 0x40), dy = MF32(v + 0x44) - MF32(ped + 0x44);
        float fx = MF32(ped + 0x20), fy = MF32(ped + 0x24); /* the player's forward vector */
        float ahead = dx * fx + dy * fy, side = dx * fy - dy * fx;
        float dist = sqrtf(dx * dx + dy * dy);
        const char *where = fabsf(ahead) >= fabsf(side) ? (ahead >= 0 ? "AHEAD" : "BEHIND") : (side >= 0 ? "TO YOUR RIGHT" : "TO YOUR LEFT");
        if (rt_verbose) rt_log("trainer: vehicle slot %d at %.1f,%.1f,%.1f (player %.1f,%.1f,%.1f) model %d flags %08x\n", i, MF32(v + 0x40), MF32(v + 0x44), MF32(v + 0x48),
                               MF32(ped + 0x40), MF32(ped + 0x44), MF32(ped + 0x48), (int)MS16(v + 0x7c), M32(v + 0x1c0));
        last_spawned = v;
        char s[64]; snprintf(s, sizeof s, "SPAWNED %.0f M %s", dist, where); say(s);
        return;
    }
    say("COULD NOT SPAWN (NO ROAD NODE OR NO POOL SLOT)");
}

static void set_character(CPU *c, int model) {
    uint64_t ped = player_ped(c);
    if (!ped) return;
    CPU keep = *c;
    rt_invoke(c, G_BASE + FN_REQUEST_MODEL, 2, (uint64_t)model, 1ull);
    rt_invoke(c, G_BASE + FN_LOAD_ALL_MODELS, 1, 0ull);
    rt_invoke(c, G_BASE + FN_PED_SET_MODEL, 2, ped, (uint64_t)model);
    *c = keep;
    say("CHARACTER CHANGED");
}

/* LCS_TRAINER_KEYS="frame:Key,frame:Key" (tests): press keys on given frames, e.g. "3000:F10,3010:Down,3020:Return". */
static void test_keys(void) {
    static const char *next; static int init;
    if (!init) { init = 1; next = getenv("LCS_TRAINER_KEYS"); }
    while (next && *next) {
        unsigned frame; char name[32]; int used = 0;
        if (sscanf(next, "%u:%31[^,]%n", &frame, name, &used) != 2) { next = 0; return; }
        if (plat.frames < frame) return;
        trainer_key((int)SDL_GetScancodeFromName(name), 1);
        trainer_take_changed();
        next += used;
        if (*next == ',') next++;
    }
}

/* LCS_CAR_TEST=<model> (tests): spawn a car, push it forward once it has settled and log its motion against game time, to
 * compare frame rates. The sums use the engine's own time step (1.0 = 20 ms of game time). */
static void car_test(CPU *c) {
    const char *m = getenv("LCS_CAR_TEST");
    if (!m || plat.in_ui || plat.loading_visible) return;
    static double t; static int phase; static double next_log; static int waited;
    if (!player_ped(c)) return;
    if (phase == 0 && ++waited < 300) return;
    t += MF32(G_BASE + 0x8722dc) * 0.02;
    if (phase == 0) { spawn_vehicle(c, atoi(m)); if (!last_spawned) return; phase = getenv("LCS_CAR_DRIVE") ? 10 : 1; t = 0; return; }
    uint64_t v = last_spawned;
    if (phase >= 10) { /* LCS_CAR_DRIVE=1: the player walks to the car, gets in, accelerates to 0.4 and brakes with the S key */
        extern bool test_held[];
        static double t_mark; static float bx, by; static int step;
        int kW = SDL_SCANCODE_W, kS = SDL_SCANCODE_S, kF = SDL_SCANCODE_F;
        uint64_t ped = player_ped(c);
        float spd = sqrtf(MF32(v + 0x90) * MF32(v + 0x90) + MF32(v + 0x94) * MF32(v + 0x94));
        if (phase == 10) {
            float dx = MF32(v + 0x40) - MF32(ped + 0x40), dy = MF32(v + 0x44) - MF32(ped + 0x44);
            test_held[kW] = 1;
            if (dx * dx + dy * dy < 2.2f * 2.2f) { test_held[kW] = 0; phase = 11; t_mark = t; }
            else if (t > 15) { test_held[kW] = 0; phase = 3; rt_log("cartest drive: never reached the car\n"); }
        } else if (phase == 11) {
            test_held[kF] = (t - t_mark) < 0.15;
            CPU keep = *c; uint64_t pv = rt_invoke(c, G_BASE + FN_FIND_PLAYER_VEHICLE, 0); *c = keep;
            if (pv) { phase = 12; t_mark = t; }
            else if (t - t_mark > 3.0) t_mark = t; /* try the key again */
            else if (t - t_mark > 2.0) test_held[kF] = 0;
        } else if (phase == 12) {
            if (t - t_mark > 2.0) { phase = 13; t_mark = t; }
        } else if (phase == 13) {
            test_held[kW] = 1;
            if (spd >= 0.4f || t - t_mark > 12.0) { test_held[kW] = 0; test_held[kS] = 1; phase = 14; t_mark = t; bx = MF32(v + 0x40); by = MF32(v + 0x44); step = 0;
                rt_log("cartest brake at t=%.2f speed=%.3f (%.2f s of throttle) step %.3f\n", t, spd, t - 0, MF32(G_BASE + 0x8722dc)); }
        } else if (phase == 14) {
            if (t - t_mark >= step * 0.25) {
                float dx = MF32(v + 0x40) - bx, dy = MF32(v + 0x44) - by;
                rt_log("cartest brake dt=%.2f dist=%.2f speed=%.4f\n", t - t_mark, sqrtf(dx * dx + dy * dy), spd); step++;
            }
            if (spd < 0.003f || t - t_mark > 8.0) { test_held[kS] = 0; phase = 3; rt_log("cartest done\n"); }
        }
        return;
    }
    if (phase == 1 && t >= 4.0) {
        MF32(v + 0x90) = -MF32(v + 0x20) * 0.3f; MF32(v + 0x94) = -MF32(v + 0x24) * 0.3f; MF32(v + 0x98) = 0;
        phase = 2; next_log = t;
    }
    if (phase == 2 && t >= next_log) {
        float sp = sqrtf(MF32(v + 0x90) * MF32(v + 0x90) + MF32(v + 0x94) * MF32(v + 0x94));
        rt_log("cartest t=%.2f pos=%.2f,%.2f z=%.3f speed=%.4f health=%.0f\n", t - 4.0, MF32(v + 0x40), MF32(v + 0x44), MF32(v + 0x48), sp, MF32(v + 0x1f4));
        next_log += 0.5;
        if (t - 4.0 > 12.0) phase = 3;
    }
}

void trainer_tick(CPU *c) {
    test_keys();
    car_test(c);
    if (!pending.type) return;
    int type = pending.type;
    pending.type = 0;
    if (plat.in_ui || plat.loading_visible) return;
    switch (type) {
    case A_TIME: {
        CPU keep = *c;
        rt_invoke(c, G_BASE + FN_SET_GAME_CLOCK, 2, (uint64_t)pending.a, (uint64_t)pending.b);
        *c = keep;
        char s[40]; snprintf(s, sizeof s, "TIME SET TO %02d:%02d", pending.a, pending.b); say(s);
        break;
    }
    case A_TELEPORT: teleport(c, pending.x, pending.y); break;
    case A_VEHICLE: spawn_vehicle(c, pending.a); break;
    case A_CHARACTER: set_character(c, pending.a); break;
    }
    if (rt_verbose) rt_log("trainer: %s\n", status);
}

/* ---------------------------------------------------------------- drawing */

extern void G_48488c_orig(CPU *c);

/* CHud::DrawAfterFade runs every frame while playing: the menu is drawn after it. */
void G_48488c(CPU *c) {
    CPU entry = *c;
    G_48488c_orig(c);
    CPU after = *c;
    *c = entry;
    trainer_draw(c);
    if (stats_on) {
        *c = entry;
        stats_draw(c);
    }
    *c = after;
}

void trainer_draw(CPU *c) {
    if (!open_) return;
    if (plat.in_ui) { open_ = 0; changed_ = 1; return; }
    static const char *titles[] = {"TRAINER", "TIME", "TELEPORT", "SPAWN VEHICLE", "CHARACTER"};
    const float x0 = 14, y0 = 36, w = 232, row = 14.5f;
    const int visible = 14;
    int n = count_of(page);
    if (sel[page] < top[page]) top[page] = sel[page];
    if (sel[page] >= top[page] + visible) top[page] = sel[page] - visible + 1;
    int last = top[page] + visible < n ? top[page] + visible : n;
    host_ui_begin(c);
    host_ui_rect(c, x0, y0, w, 28 + (last - top[page]) * row + 34, 0xd0000000);
    host_ui_rect(c, x0, y0, w, 2, 0xff000099);
    host_ui_text(c, titles[page], x0 + 10, y0 + 7, 0.52f, 0xffffffff);
    for (int i = top[page]; i < last; i++) {
        float y = y0 + 28 + (i - top[page]) * row;
        int on = i == sel[page];
        if (on) host_ui_rect(c, x0 + 4, y - 1, w - 8, row - 1, 0xff000099);
        const char *label = "";
        char buf[48];
        switch (page) {
        case P_ROOT: label = root_items[i]; break;
        case P_TIME:
            if (i == 0) snprintf(buf, sizeof buf, "HOUR   < %02d >", hour);
            else if (i == 1) snprintf(buf, sizeof buf, "MINUTE   < %02d >", minute);
            else snprintf(buf, sizeof buf, "%s", time_items[i]);
            label = buf; break;
        case P_TELEPORT: label = trainer_places[i].name; break;
        case P_VEHICLE: label = trainer_cars[i].name; break;
        default: label = trainer_peds[i].name; break;
        }
        host_ui_text(c, label, x0 + 12, y + 1, 0.40f, 0xffffffff);
    }
    float fy = y0 + 28 + (last - top[page]) * row + 4;
    if (status[0] && plat.frames < status_until) host_ui_text(c, status, x0 + 10, fy, 0.36f, 0xff66ddff);
    host_ui_text(c, page == P_TIME ? "UP DOWN  LEFT RIGHT  ENTER" : "UP DOWN  ENTER  BACKSPACE", x0 + 10, fy + 12, 0.30f, 0xffbfbfbf);
    host_ui_end(c);
}
