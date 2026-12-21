/* Float literals inside the engine's shadow code, scaled by the draw distance (see CONST_SCALE in translator/lift.py).
 * kind 0: a distance (x k), 1: a squared distance (x k^2), 2: lane width (negated for left_hand_traffic). */
#include "rt.h"
#include "tweaks.h"
#include <string.h>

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
