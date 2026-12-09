/* Loose-file mods for data_main.wad (mods.c). All functions accept m == NULL (no mods). */
#pragma once
#include <stdint.h>
#include <stdio.h>

struct Mods;
struct Mods *mods_open(FILE *f, const char *path);
size_t mods_read(struct Mods *m, FILE *f, void *buf, size_t n);
int64_t mods_length(struct Mods *m, int64_t real);
