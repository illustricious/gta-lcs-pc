#pragma once
#include "windows.h"
#define CSIDL_PERSONAL 5
#define CSIDL_FLAG_CREATE 0x8000
/* "My Documents": ~/Documents */
static inline long SHGetFolderPathA(void *w, int folder, void *token, DWORD flags, char *out) {
    (void)w; (void)folder; (void)token; (void)flags;
    const char *home = getenv("HOME");
    if (!home || !*home) return -1;
    snprintf(out, MAX_PATH, "%s/Documents", home);
    mkdir(out, 0755);
    return 0;
}
