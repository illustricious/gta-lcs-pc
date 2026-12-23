/* Performance overlay (Settings > Graphics, F9, or show_stats=1 in lcs.ini): renderer, GPU, frame rate, frame times, memory and CPU load.
 * Drawn after the HUD while playing. While it is on, the same numbers go to lcs.log every 5 seconds. While it is off,
 * nothing is measured, drawn or logged. */
#include "rt.h"
#include "platform.h"
#include "trainer.h"
#include "tweaks.h"
#include <SDL3/SDL.h>
#include <stdio.h>
#include <string.h>
#ifdef _WIN32
#include <windows.h>
#include <psapi.h>
#else
#include <sys/resource.h>
#include <unistd.h>
#ifdef __APPLE__
#include <mach/mach.h>
#endif
#endif

int stats_on; /* show_stats in lcs.ini */

/* Memory of this process in MiB: what Activity Monitor / Task Manager show for it. */
static double memory_mb(void) {
#ifdef _WIN32
    PROCESS_MEMORY_COUNTERS m;
    return K32GetProcessMemoryInfo(GetCurrentProcess(), &m, sizeof m) ? m.WorkingSetSize / 1048576.0 : 0;
#elif defined(__APPLE__)
    task_vm_info_data_t info;
    mach_msg_type_number_t n = TASK_VM_INFO_COUNT;
    return task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&info, &n) == KERN_SUCCESS ? info.phys_footprint / 1048576.0 : 0;
#else
    long pages = 0, resident = 0;
    FILE *f = fopen("/proc/self/statm", "r");
    if (f) { if (fscanf(f, "%ld %ld", &pages, &resident) != 2) resident = 0; fclose(f); }
    return resident * (double)sysconf(_SC_PAGESIZE) / 1048576.0;
#endif
}

/* CPU time of all threads in seconds. */
static double cpu_seconds(void) {
#ifdef _WIN32
    FILETIME created, exited, kernel, user;
    if (!GetProcessTimes(GetCurrentProcess(), &created, &exited, &kernel, &user)) return 0;
    ULARGE_INTEGER k = {{kernel.dwLowDateTime, kernel.dwHighDateTime}}, u = {{user.dwLowDateTime, user.dwHighDateTime}};
    return (k.QuadPart + u.QuadPart) * 1e-7;
#else
    struct rusage r;
    if (getrusage(RUSAGE_SELF, &r)) return 0;
    return r.ru_utime.tv_sec + r.ru_stime.tv_sec + (r.ru_utime.tv_usec + r.ru_stime.tv_usec) * 1e-6;
#endif
}

static char lines[5][96];
static Uint64 last_frame, window_start, last_log; /* the measurement in progress */
static double cpu_start, worst;
static unsigned frames;

void stats_set(int on) {
    stats_on = on != 0;
    window_start = last_log = 0; /* measure afresh: never show numbers from before */
    lines[0][0] = 0;
    tweaks_save("show_stats", stats_on ? "1" : "0");
}

/* Called once per frame; the numbers are refreshed twice a second. */
static void sample(void) {
    Uint64 now = SDL_GetTicksNS();
    if (!window_start || now - last_frame > 1000000000ull) { /* first frame, or back from a menu: start over */
        window_start = last_frame = now;
        cpu_start = cpu_seconds();
        frames = 0, worst = 0;
        return;
    }
    double ms = (now - last_frame) / 1e6;
    last_frame = now;
    if (ms > worst) worst = ms;
    frames++;
    double span = (now - window_start) / 1e9;
    if (span < 0.5) return;
    double cpu = cpu_seconds();
    char cap[24] = "OFF";
    if (plat.fps_cap) snprintf(cap, sizeof cap, "%d", plat.fps_cap);
    snprintf(lines[0], sizeof lines[0], "%.0f FPS   %.1f MS (WORST %.1f)   CAP %s%s", frames / span, span * 1000.0 / frames, worst, cap, plat.vsync ? "  VSYNC" : "");
    snprintf(lines[1], sizeof lines[1], "%s", rt_gl_renderer);
    snprintf(lines[2], sizeof lines[2], "GPU: %s", rt_gl_device[0] ? rt_gl_device : "SYSTEM DEFAULT");
    snprintf(lines[3], sizeof lines[3], "RAM %.0f MB   CPU %.0f%% OF ONE CORE", memory_mb(), 100.0 * (cpu - cpu_start) / span);
    snprintf(lines[4], sizeof lines[4], "RENDER %dX%d   WINDOW %dX%d", plat.width, plat.height, plat.win_w, plat.win_h);
    if (now - last_log >= 5000000000ull) {
        last_log = now;
        rt_log("stats: %s | %s | %s | %s | %s\n", lines[0], lines[1], lines[2], lines[3], lines[4]);
    }
    window_start = now, cpu_start = cpu, frames = 0, worst = 0;
}

void stats_draw(CPU *c) {
    if (!stats_on || plat.in_ui || plat.loading_visible) return;
    sample();
    if (!lines[0][0]) return;
    const float x = 150, y = 6, row = 11.0f;
    host_ui_begin(c);
    host_ui_rect(c, x, y, 250, 5 * row + 6, 0xc0000000);
    for (int i = 0; i < 5; i++) host_ui_text(c, lines[i], x + 6, y + 3 + i * row, 0.30f, i ? 0xffffffff : 0xff66ff66);
    host_ui_end(c);
}
