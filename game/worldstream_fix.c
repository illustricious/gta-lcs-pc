/* Freeze for good during a LoadScene (cutscene change, warp, respawn): a bug of the game itself (libGame 2.4.379).
 *
 * cWorldStream::CancelStreaming holds the world stream's mutex while it cancels the sector read it asked for. If the
 * file thread has not started on that read yet, cUmdStream::Cancel runs the completion callback right there, on the
 * same thread, and cWorldStream::StreamingCallback locks the same mutex. The game creates it non-recursive, so the game
 * thread waits for itself and the render thread waits for the game thread. Making the mutex recursive lets the callback
 * through; it then sees the cancel flag and only signals that the request is finished. */
#include "rt.h"

#define G_BASE 0x200000000ull
#define WORLD_STREAM_MUTEX 0x875720 /* cUmdMutex, a pthread_mutex_t at its start */

extern void G_39bdfc_orig(CPU *c);

void G_39bdfc(CPU *c) { /* cWorldStream::CancelStreaming(bool) */
    /* bits 14-15 of the first word are Bionic's mutex type, 1 = recursive (see mutex_lock in runtime/rt_libc.c) */
    __atomic_or_fetch((uint32_t *)(G_BASE + WORLD_STREAM_MUTEX), 0x4000, __ATOMIC_SEQ_CST);
    G_39bdfc_orig(c);
}
