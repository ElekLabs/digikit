/* text_builder.h: the menu's text builder. Hand-written. */
#ifndef TEXT_BUILDER_H
#define TEXT_BUILDER_H
#include <stdint.h>
#include <dk/platform/ui.h>

typedef struct txt {
    char b[DK_UI_LIST_TEXT];
    int n;
} txt;

void t_init(txt *t);
txt *t_c(txt *t, char c);
txt *t_s(txt *t, const char *s);
txt *t_b(txt *t, const uint8_t *s, int max);
/* The name of a missing module as the runtime keeps it (usb-bulk), in upper case. */
txt *t_needs(txt *t, const uint8_t *s);
txt *t_num(txt *t, uint32_t v);
txt *t_int(txt *t, int32_t v);
char upper(char c);
/* Copies `s` into the `max` bytes at `dst`, cut and NUL filled. */
void copy_text(uint8_t *dst, int max, const char *s);

#endif
