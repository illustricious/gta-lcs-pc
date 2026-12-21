/* Float literals inside the engine's shadow code, scaled by the draw distance (see CONST_SCALE in translator/lift.py).
 * kind 0: a distance (x k), 1: a squared distance (x k^2), 2: lane width (negated for left_hand_traffic). */
#include "rt.h"
#include "tweaks.h"
#include <string.h>
#include <stdlib.h>
#include <stdint.h>

uint32_t rt_scale_f32(uint32_t bits, int kind) {
    if (kind == 2) return tweaks_left_hand_traffic() ? bits ^ 0x80000000u : bits; /* lane side */
    float k = tweaks_draw_distance();
    k = k < 1.0f ? 1.0f : k > 3.0f ? 3.0f : k;
    float f;
    memcpy(&f, &bits, 4);
    f *= kind ? k * k : k;
    memcpy(&bits, &f, 4);
    return bits;
}

/* CVehicle::ProcessWheel compares and applies the brake force per frame, unscaled, while the grip limit it is held to is
 * multiplied by the time step (0x4f7414). At 120 fps the same pedal brakes 4x as hard per second as at 30. The factor
 * is 1.0 at the 30 fps step (1/30 s = 1.667 steps of 20 ms), so the original feel is kept there. */
float rt_brake_scale(void) {
    static int off = -1;
    if (off < 0) off = getenv("LCS_RS_VERIFY") || getenv("LCS_NO_RATEFIX");
    if (off) return 1.0f;
    float step;
    uint32_t b = *(volatile uint32_t *)(uintptr_t)(0x200000000ull + 0x8722dc);
    memcpy(&step, &b, 4);
    return step > 0.0f && step < 10.0f ? step * 0.6f : 1.0f;
}
