/* Trainer menu (F10), see trainer.c. */
#pragma once
#include "recomp.h"
int trainer_key(int scancode, int down); /* returns 1 when the key belongs to the trainer */
int trainer_button(int up, int down, int left, int right, int a, int b, int pressed);
int trainer_is_open(void);
int trainer_take_changed(void); /* 1 once after the menu opened or closed */
void trainer_tick(CPU *c); /* runs queued actions on the game thread */
void trainer_draw(CPU *c);
/* performance overlay (stats_overlay.c) */
extern int stats_on;
void stats_set(int on); /* switches it and saves show_stats */
void stats_draw(CPU *c);
/* 2D drawing helpers of the host menu (frontend.c) */
void host_ui_begin(CPU *c);
void host_ui_rect(CPU *c, float x, float y, float w, float h, unsigned rgba);
void host_ui_text(CPU *c, const char *s, float x, float y, float scale, unsigned rgba);
void host_ui_end(CPU *c);
