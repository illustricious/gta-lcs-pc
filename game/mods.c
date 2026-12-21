/* Loose-file mods: <folder of lcs.exe>/mods/<path inside the WAD> replaces that file of data_main.wad.
 * Files can also be grouped as mods/<mod name>/<path>. Folders starting with '_' or '.' are skipped; when two
 * mods replace the same file, the one later in alphabetical order wins.
 * The WAD on disk is never written. When the game reads the file table, the entry of every replaced file is
 * pointed past the end of the WAD, and reads from that area are served from the loose file.
 * Entries are keyed by CRC-32 (no final XOR) of the lower-case path; the whole WAD is XORed 0xaf/0x66 by
 * absolute byte parity. */
#define _CRT_SECURE_NO_WARNINGS
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "rt.h"
#include "mods.h"

#define MAX_MODS 20000 /* a fully unpacked WAD is about 10,000 files */
typedef struct { uint8_t raw[48]; } FatEntry; /* u32 hash, a, b, c; u64 offset, size, size2, flags */
/* tiny files are held in memory (encrypted); the rest are opened and read from disk when the game asks for them */
typedef struct { char name[MAX_PATH]; uint64_t offset, size; uint8_t *data; char *path; } Mod;
#define IN_MEMORY (32ll << 10)
struct Mods {
    uint64_t fat_pos, fat_len, end;
    uint8_t *fat; /* patched table, encrypted as on disk */
    int count;
    int *order, norder; /* replaced files by position in the WAD (their offsets only grow), for a binary search */
    Mod mod[MAX_MODS];
};

static void wad_crypt(uint8_t *d, size_t n, uint64_t off) { for (size_t i = 0; i < n; i++) d[i] ^= ((off + i) & 1) ? 0x66 : 0xaf; }

static uint32_t path_hash(const char *s) {
    uint32_t h = 0xffffffffu;
    for (; *s; s++) {
        h ^= (uint8_t)(*s >= 'A' && *s <= 'Z' ? *s + 32 : *s);
        for (int k = 0; k < 8; k++) h = (h >> 1) ^ (0xedb88320u & (0u - (h & 1)));
    }
    return h;
}

static int read_plain(FILE *f, void *buf, size_t n, uint64_t off) {
    if (_fseeki64(f, (long long)off, SEEK_SET) || fread(buf, 1, n, f) != n) return 0;
    wad_crypt(buf, n, off);
    return 1;
}

static void scan(struct Mods *m, const char *root, const char *rel) {
    char pattern[MAX_PATH * 2];
    WIN32_FIND_DATAA fd;
    snprintf(pattern, sizeof pattern, "%s/%s*", root, rel);
    HANDLE h = FindFirstFileA(pattern, &fd);
    if (h == INVALID_HANDLE_VALUE) return;
    do {
        char name[MAX_PATH], full[MAX_PATH * 2];
        if (fd.cFileName[0] == '.' || fd.cFileName[0] == '_') continue; /* also "." and ".." */
        snprintf(name, sizeof name, "%s%s", rel, fd.cFileName);
        if (fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) {
            strncat(name, "/", sizeof name - strlen(name) - 1);
            scan(m, root, name);
            continue;
        }
        snprintf(full, sizeof full, "%s/%s", root, name);
        long long size = ((long long)fd.nFileSizeHigh << 32) | fd.nFileSizeLow;
        if (m->count >= MAX_MODS || size <= 0 || size >= (1ll << 32)) { rt_log("mods: cannot load %s\n", name); continue; }
        uint8_t *data = 0;
        if (size < IN_MEMORY) {
            FILE *f = fopen(full, "rb");
            data = f ? malloc((size_t)size) : 0;
            if (!data || fread(data, 1, (size_t)size, f) != (size_t)size) { free(data); if (f) fclose(f); rt_log("mods: cannot load %s\n", name); continue; }
            fclose(f);
        }
        Mod *x = &m->mod[m->count++];
        snprintf(x->name, sizeof x->name, "%s", name);
        x->data = data;
        x->path = data ? 0 : _strdup(full);
        x->size = (uint64_t)size;
        x->offset = 0; /* set once the entry is found in the table */
        if (m->count <= 40) rt_log("mods: %s (%lld bytes)\n", name, size);
        else if (m->count == 41) rt_log("mods: more files follow, not listed one by one\n");
    } while (FindNextFileA(h, &fd));
    FindClose(h);
}

static int by_name(const void *a, const void *b) { return _stricmp(((const Mod *)a)->name, ((const Mod *)b)->name); }

/* A file called h_<8 hex digits>[.ext] (what worldtool unpack writes for files whose name is unknown) names the entry by
 * its hash, in whatever folder it sits. */
static int hash_name(const char *path, uint32_t *hash) {
    const char *base = path;
    for (const char *p = path; *p; p++) if (*p == '/' || *p == '\\') base = p + 1;
    if (base[0] != 'h' || base[1] != '_') return 0;
    char *end;
    unsigned long long v = strtoull(base + 2, &end, 16);
    if (end != base + 10 || (*end && *end != '.')) return 0;
    *hash = (uint32_t)v;
    return 1;
}

/* index of the table entry for a path, or n */
static uint32_t find_entry(const FatEntry *fat, uint32_t n, const char *path) {
    uint32_t want = path_hash(path), h, i = 0;
    hash_name(path, &want);
    for (; i < n; i++) {
        memcpy(&h, fat[i].raw, 4);
        if (h == want) break;
    }
    return i;
}

struct Mods *mods_open(FILE *f, const char *path) {
    const char *base = path;
    for (const char *p = path; *p; p++) if (*p == '/' || *p == '\\') base = p + 1;
    if (_stricmp(base, "data_main.wad")) return 0;

    char root[MAX_PATH];
    GetModuleFileNameA(0, root, sizeof root);
    char *slash = strrchr(root, '\\');
    if (!slash) slash = strrchr(root, '/');
    if (!slash) return 0;
    snprintf(slash, sizeof root - (slash - root), "/mods");
    if (GetFileAttributesA(root) == INVALID_FILE_ATTRIBUTES) return 0;

    struct Mods *m = calloc(1, sizeof *m);
    scan(m, root, "");
    qsort(m->mod, m->count, sizeof *m->mod, by_name);
    uint32_t ndirs = 0, n = 0;
    FatEntry *fat = 0;
    if (!m->count || !read_plain(f, &ndirs, 4, 2048) || ndirs >= 100000) goto none;
    uint64_t pos = 2052 + (uint64_t)ndirs * 8;
    if (!read_plain(f, &n, 4, pos) || !n || n >= 100000) goto none;
    m->fat_pos = pos + 4;
    m->fat_len = (uint64_t)n * sizeof(FatEntry);
    fat = malloc((size_t)m->fat_len);
    if (!read_plain(f, fat, (size_t)m->fat_len, m->fat_pos)) goto none;
    _fseeki64(f, 0, SEEK_END);
    m->end = ((uint64_t)_ftelli64(f) + 2047) & ~2047ull;

    int used = 0;
    for (int k = 0; k < m->count; k++) {
        Mod *x = &m->mod[k];
        uint32_t i = find_entry(fat, n, x->name);
        const char *sub = strchr(x->name, '/');
        if (i == n && sub) i = find_entry(fat, n, sub + 1); /* mods/<mod name>/<path> */
        if (i == n) { rt_log("mods: %s is not a file of data_main.wad, ignored\n", x->name); continue; }
        uint64_t current;
        memcpy(&current, fat[i].raw + 16, 8);
        for (int j = 0; j < k; j++)
            if (m->mod[j].offset && m->mod[j].offset == current) {
                rt_log("mods: %s overrides %s\n", x->name, m->mod[j].name);
                used--; /* the same WAD file again */
            }
        x->offset = m->end;
        memcpy(fat[i].raw + 16, &x->offset, 8);
        memcpy(fat[i].raw + 24, &x->size, 8);
        memcpy(fat[i].raw + 32, &x->size, 8);
        if (x->data) wad_crypt(x->data, (size_t)x->size, x->offset);
        m->end = (m->end + x->size + 2047) & ~2047ull;
        used++;
    }
    if (!used) goto none;
    m->order = malloc(sizeof(int) * (size_t)m->count);
    for (int k = 0; k < m->count; k++) if (m->mod[k].offset) m->order[m->norder++] = k;
    wad_crypt((uint8_t *)fat, (size_t)m->fat_len, m->fat_pos);
    m->fat = (uint8_t *)fat;
    _fseeki64(f, 0, SEEK_SET);
    rt_log("mods: %d file(s) replaced\n", used);
    return m; /* kept for the life of the process: the game holds the WAD open */
none:
    for (int k = 0; k < m->count; k++) { free(m->mod[k].data); free(m->mod[k].path); }
    free(fat);
    free(m);
    _fseeki64(f, 0, SEEK_SET);
    return 0;
}

/* copy the part of [src_pos, src_pos+len) that overlaps the request; returns the end of the copy in buf */
static size_t overlay(uint8_t *buf, uint64_t pos, size_t n, const uint8_t *src, uint64_t src_pos, uint64_t len) {
    uint64_t lo = pos > src_pos ? pos : src_pos, hi = pos + n < src_pos + len ? pos + n : src_pos + len;
    if (lo >= hi) return 0;
    memcpy(buf + (lo - pos), src + (lo - src_pos), (size_t)(hi - lo));
    return (size_t)(hi - pos);
}

/* Opening a file costs far more than reading from it (every open is scanned by antivirus), so the last few stay open. */
#define OPEN_CACHE 32
static struct { const Mod *mod; HANDLE h; } open_files[OPEN_CACHE];
static unsigned open_next;
static SRWLOCK open_lock = SRWLOCK_INIT;

static HANDLE open_cached(const Mod *x) {
    AcquireSRWLockExclusive(&open_lock);
    HANDLE h = INVALID_HANDLE_VALUE;
    for (int i = 0; i < OPEN_CACHE; i++) if (open_files[i].mod == x) h = open_files[i].h;
    if (h == INVALID_HANDLE_VALUE) {
        h = CreateFileA(x->path, GENERIC_READ, FILE_SHARE_READ, 0, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, 0);
        if (h != INVALID_HANDLE_VALUE) {
            unsigned i = open_next++ % OPEN_CACHE;
            if (open_files[i].mod) CloseHandle(open_files[i].h);
            open_files[i].mod = x; open_files[i].h = h;
        }
    }
    ReleaseSRWLockExclusive(&open_lock);
    return h;
}

static size_t overlay_file(uint8_t *buf, uint64_t pos, size_t n, const Mod *x) {
    uint64_t lo = pos > x->offset ? pos : x->offset, hi = pos + n < x->offset + x->size ? pos + n : x->offset + x->size;
    if (lo >= hi) return 0;
    uint8_t *to = buf + (lo - pos);
    HANDLE h = open_cached(x);
    OVERLAPPED ov = {0}; /* a read at an offset: safe for several threads sharing the handle */
    ov.Offset = (DWORD)(lo - x->offset); ov.OffsetHigh = (DWORD)((lo - x->offset) >> 32);
    DWORD got = 0;
    int ok = h != INVALID_HANDLE_VALUE && ReadFile(h, to, (DWORD)(hi - lo), &got, &ov) && got == hi - lo;
    if (!ok) { rt_log("mods: read of %s failed\n", x->name); return 0; }
    wad_crypt(to, (size_t)(hi - lo), lo);
    return (size_t)(hi - pos);
}

size_t mods_read(struct Mods *m, FILE *f, void *buf, size_t n) {
    uint64_t pos = (uint64_t)_ftelli64(f);
    size_t got = fread(buf, 1, n, f);
    if (!m) return got;
    overlay(buf, pos, got, m->fat, m->fat_pos, m->fat_len);
    int lo = 0, hi = m->norder; /* first replaced file that ends after pos */
    while (lo < hi) {
        int mid = (lo + hi) / 2;
        const Mod *y = &m->mod[m->order[mid]];
        if (y->offset + y->size <= pos) lo = mid + 1; else hi = mid;
    }
    for (int k = lo; k < m->norder; k++) {
        const Mod *x = &m->mod[m->order[k]];
        if (x->offset >= pos + n) break;
        size_t end = x->path ? overlay_file(buf, pos, n, x) : overlay(buf, pos, n, x->data, x->offset, x->size);
        if (end > got) got = end;
    }
    _fseeki64(f, (long long)(pos + got), SEEK_SET);
    return got;
}

int64_t mods_length(struct Mods *m, int64_t real) { return m ? (int64_t)m->end : real; }
