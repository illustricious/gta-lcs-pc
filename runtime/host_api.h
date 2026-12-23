/* What the runtime needs from the host application (game/ implements these). The runtime includes no header of
 * game/; build.py compiles it without game/ on the include path, so a new dependency fails to build. */
#pragma once
#include <stdint.h>
#include <stdio.h>

struct SDL_Window;

/* window and frame loop */
void platform_present(void);
void host_set_display_mode(int mode);
void host_cover_display(struct SDL_Window *w);

/* path of the log, shown by rt_fatal's message box; empty before it is opened */
extern char rt_log_path[];

/* post-processing settings: sharpen, fxaa, vignette, brightness, contrast, saturation */
void tweaks_fx(float out[6]);
extern char rt_gl_renderer[96], rt_gl_device[96]; /* what draws, for the performance overlay */

/* replaced files inside an asset archive; all functions accept m == NULL (no replacements) */
struct Mods;
struct Mods *mods_open(FILE *f, const char *path);
size_t mods_read(struct Mods *m, FILE *f, void *buf, size_t n);
int64_t mods_length(struct Mods *m, int64_t real);
