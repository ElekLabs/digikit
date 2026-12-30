/* page_title: the text of the device page's title and cell values. */
#ifndef PAGE_TITLE_H
#define PAGE_TITLE_H
#include "track_input.h"

#define PAGE_TITLE_MAX 40u

/* Appends `from` in capitals, as stock cells show text. Returns the new length. */
uint32_t page_title_append_capitals(char *to, uint32_t at, uint32_t cap, const char *from);

/* A title such as "T3 GRAVITY", "T3 GRAVITY TAKEN", "T3 NO GENERATOR" or "NO TRACK". */
void page_title_make(char title[PAGE_TITLE_MAX], const track_input *in);

#endif
