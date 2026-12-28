/* Explicit diagnostic: validate the installed WAD and the
 * MP3 decoder together, without starting a game or modifying a save. */
#include "rt.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static int read_wad(FILE *f, void *buffer, size_t bytes) {
    int64_t position = _ftelli64(f);
    if (fread(buffer, 1, bytes, f) != bytes) return 0;
    unsigned char *p = buffer;
    for (size_t i = 0; i < bytes; i++) p[i] ^= ((position + i) & 1) ? 0x66 : 0xaf;
    return 1;
}

/* LCS_MP3_DUMP=<folder>: decode each entry the way MP3Stream does and write the PCM, to compare two builds. The
 * calls go through imp_mpg123_*, which is whatever the game itself is bound to. */
#define M(name) void imp_mpg123_##name(CPU *);
M(new) M(param) M(delete) M(format_all) M(open_feed) M(feed) M(getformat) M(info) M(outblock) M(read) M(feedseek)
#undef M

static uint64_t mp3_call(CPU *c, void (*fn)(CPU *), uint64_t a, uint64_t b, uint64_t d, uint64_t e) {
    CPU saved = *c;
    c->x[0] = a; c->x[1] = b; c->x[2] = d; c->x[3] = e;
    fn(c);
    uint64_t result = c->x[0];
    *c = saved;
    return result;
}

/* feed `bytes` in 16 KiB pieces, reading whole blocks in between, as MP3Stream::FillBuffer does */
static void dump_run(CPU *c, uint64_t h, const unsigned char *mp3, size_t bytes, unsigned char *block, size_t outblock,
                     FILE *out, size_t *total, int *last) {
    size_t at = 0;
    for (;;) {
        uint64_t done = 0;
        int r = (int32_t)mp3_call(c, imp_mpg123_read, h, (uint64_t)block, outblock, (uint64_t)&done);
        if (done && done <= outblock) { fwrite(block, 1, (size_t)done, out); *total += (size_t)done; }
        *last = r;
        if (r == 0 || r == -11) continue;
        if (r != -10 || at >= bytes) return;
        size_t n = bytes - at < 0x4000 ? bytes - at : 0x4000;
        mp3_call(c, imp_mpg123_feed, h, (uint64_t)(mp3 + at), n, 0);
        at += n;
    }
}

static void dump_entry(CPU *c, const char *dir, uint32_t hash, const unsigned char *mp3, size_t bytes) {
    char path[600];
    snprintf(path, sizeof path, "%s/%08x.pcm", dir, hash);
    FILE *out = fopen(path, "wb");
    if (!out) return;
    int error = 0, channels = 0, encoding = 0, last = 0;
    int64_t rate = 0, offset = -1;
    unsigned char info[64] = {0};
    uint64_t h = mp3_call(c, imp_mpg123_new, 0, (uint64_t)&error, 0, 0);
    mp3_call(c, imp_mpg123_param, h, 2, 0x20, 0);
    mp3_call(c, imp_mpg123_format_all, h, 0, 0, 0);
    mp3_call(c, imp_mpg123_open_feed, h, 0, 0, 0);
    size_t first = bytes < 0x1400 ? bytes : 0x1400, total = 0;
    mp3_call(c, imp_mpg123_feed, h, (uint64_t)mp3, first, 0);
    int got = (int32_t)mp3_call(c, imp_mpg123_getformat, h, (uint64_t)&rate, (uint64_t)&channels, (uint64_t)&encoding);
    int informed = (int32_t)mp3_call(c, imp_mpg123_info, h, (uint64_t)info, 0, 0);
    size_t outblock = (size_t)mp3_call(c, imp_mpg123_outblock, h, 0, 0, 0);
    unsigned char *block = malloc(outblock ? outblock : 1);
    int bitrate; memcpy(&bitrate, info + 36, 4);
    /* from the start */
    dump_run(c, h, mp3 + first, bytes - first, block, outblock, out, &total, &last);
    size_t head = total;
    int head_last = last;
    /* a jump into the middle (MP3Stream::Start), then back to the start (the loop) */
    dump_run(c, h, mp3 + bytes / 2 + 123, bytes / 4, block, outblock, out, &total, &last);
    size_t jump = total - head;
    mp3_call(c, imp_mpg123_feedseek, h, 0, 0, (uint64_t)&offset);
    dump_run(c, h, mp3, bytes / 4, block, outblock, out, &total, &last);
    rt_log("mp3-dump: %08x get=%d info=%d %lld Hz %d ch enc=%#x kbps=%d outblock=%zu head=%zu(%d) jump=%zu loop=%zu off=%lld\n",
           hash, got, informed, (long long)rate, channels, encoding, bitrate, outblock, head, head_last, jump,
           total - head - jump, (long long)offset);
    mp3_call(c, imp_mpg123_delete, h, 0, 0, 0);
    free(block);
    fclose(out);
}

int radio_probe(CPU *c, const char *path) {
    FILE *f = fopen(path, "rb");
    if (!f) { rt_log("radio-probe: cannot open %s\n", path); return 1; }
    unsigned char header[12];
    uint32_t directories = 0, count = 0;
    if (!read_wad(f, header, sizeof header) || memcmp(header, "DAWL", 4)) {
        fclose(f); return 1;
    }
    _fseeki64(f, 2048, SEEK_SET);
    if (!read_wad(f, &directories, 4) || directories > 100000) { fclose(f); return 1; }
    _fseeki64(f, directories * 8ull, SEEK_CUR);
    if (!read_wad(f, &count, 4) || !count || count > 100000) { fclose(f); return 1; }
    unsigned char *entries = malloc((size_t)count * 48);
    if (!entries || !read_wad(f, entries, (size_t)count * 48)) { free(entries); fclose(f); return 1; }
    unsigned char *mp3 = malloc(1024 * 1024);
    int16_t *pcm = malloc(65536);
    int failed = 0;
    if (!mp3 || !pcm) {
        free(entries); free(mp3); free(pcm); fclose(f); return 1;
    }
    for (uint32_t i = 0; i < count; i++) {
        unsigned char *entry = entries + i * 48;
        uint32_t hash; uint64_t offset, length;
        memcpy(&hash, entry, 4); memcpy(&offset, entry + 16, 8); memcpy(&length, entry + 24, 8);
        size_t bytes = length < 1024 * 1024 ? (size_t)length : 1024 * 1024;
        _fseeki64(f, offset, SEEK_SET);
        if (!read_wad(f, mp3, bytes)) { failed++; continue; }
        if (getenv("LCS_MP3_DUMP")) { dump_entry(c, getenv("LCS_MP3_DUMP"), hash, mp3, bytes); continue; }
        int error = 0;
        uint64_t decoder = mp3_call(c, imp_mpg123_new, 0, (uint64_t)&error, 0, 0);
        if (!decoder) { rt_log("radio-probe: %08x decoder failed %d\n", hash, error); failed++; continue; }
        int result = (int32_t)mp3_call(c, imp_mpg123_open_feed, decoder, 0, 0, 0);
        if (!result) result = (int32_t)mp3_call(c, imp_mpg123_feed, decoder, (uint64_t)mp3, bytes, 0);
        int peak = 0, channels = 0, encoding = 0;
        int64_t rate = 0;
        size_t total = 0;
        if (!result) for (int attempt = 0; attempt < 16 && !peak; attempt++) {
            uint64_t done = 0;
            result = (int32_t)mp3_call(c, imp_mpg123_read, decoder, (uint64_t)pcm, 65536, (uint64_t)&done);
            if (result == -11) { /* MPG123_NEW_FORMAT */
                mp3_call(c, imp_mpg123_getformat, decoder, (uint64_t)&rate, (uint64_t)&channels, (uint64_t)&encoding);
                continue;
            }
            if (done > 65536) break;
            total += (size_t)done;
            if (encoding == 0xd0) for (size_t j = 0; j < done / 2; j++) {
                int amplitude = pcm[j] < 0 ? -(int)pcm[j] : pcm[j];
                if (amplitude > peak) peak = amplitude;
            }
            if (result && result != -10) break; /* MPG123_NEED_MORE */
        }
        rt_log("radio-probe: %08x %lld Hz %d ch encoding=%#x decoded=%zu peak=%d %s\n",
               hash, (long long)rate, channels, encoding, total, peak, peak ? "PASS" : "FAIL");
        if (!peak) failed++;
        mp3_call(c, imp_mpg123_delete, decoder, 0, 0, 0);
    }
    rt_log("radio-probe: %u entries, %d failed\n", count, failed);
    free(entries); free(mp3); free(pcm); fclose(f);
    return failed ? 1 : 0;
}
