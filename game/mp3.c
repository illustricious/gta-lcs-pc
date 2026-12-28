/* The game's mpg123 imports, bound to the Rust decoder (engine/src/mp3.rs). Only the arguments are unpacked here. */
#include "rt.h"

typedef struct Mp3 Mp3;
Mp3 *lcs_mp3_new(void);
void lcs_mp3_delete(Mp3 *m);
int lcs_mp3_reset(Mp3 *m);
int lcs_mp3_feed(Mp3 *m, const uint8_t *bytes, size_t size);
int lcs_mp3_getformat(Mp3 *m, int64_t *rate, int *channels, int *encoding);
int lcs_mp3_bitrate(Mp3 *m);
int lcs_mp3_read(Mp3 *m, uint8_t *out, size_t size, size_t *done);

IMP(mpg123_init) { RET(0); }

IMP(mpg123_new) { /* decoder name, int *error */
    Mp3 *m = lcs_mp3_new();
    if (A(1)) *(int *)P(1) = m ? 0 : -1;
    RET(m);
}

IMP(mpg123_delete) { lcs_mp3_delete(P(0)); }

/* the game only asks for MPG123_QUIET, and accepts every output format */
IMP(mpg123_param) { RET(0); }
IMP(mpg123_format_all) { RET(0); }

IMP(mpg123_open_feed) { RETI(lcs_mp3_reset(P(0))); }

IMP(mpg123_feed) { RETI(lcs_mp3_feed(P(0), P(1), A(2))); }

IMP(mpg123_getformat) { RETI(lcs_mp3_getformat(P(0), P(1), P(2), P(3))); }

/* struct mpg123_frameinfo (48 bytes); the game reads only the bitrate at +36, to turn a time into a file offset */
IMP(mpg123_info) {
    int kbps = lcs_mp3_bitrate(P(0));
    if (!kbps) { RETI(-1); return; }
    memset(P(1), 0, 48);
    memcpy((uint8_t *)P(1) + 36, &kbps, sizeof kbps);
    RET(0);
}

/* bytes of one frame of PCM: the game reads in these steps */
IMP(mpg123_outblock) {
    int64_t rate = 0;
    int channels = 2, encoding = 0;
    lcs_mp3_getformat(P(0), &rate, &channels, &encoding);
    RET((rate && rate < 32000 ? 576 : 1152) * channels * 2);
}

IMP(mpg123_read) { RETI(lcs_mp3_read(P(0), P(1), A(2), P(3))); }

/* only used to go back to the start: the game rewinds its file itself and feeds from there */
IMP(mpg123_feedseek) { /* sample, whence, int64 *input_offset */
    if (A(3)) *(int64_t *)P(3) = 0;
    RETI(lcs_mp3_reset(P(0)));
}
