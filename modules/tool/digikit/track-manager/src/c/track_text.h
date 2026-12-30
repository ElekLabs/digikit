/* track_text: the numbers shown on screen (tracks count from 1 there, from 0 in the code). Pure logic. */
#ifndef TRACK_TEXT_H
#define TRACK_TEXT_H
#include <stdint.h>

#include "track_names.h"

/* Two digits of `track + 1` and a terminator (tracks 100 and up show the last two digits). */
static inline void track_text_number(char out[3], uint32_t track)
{
    uint32_t n = track + 1, tens = 0;
    while (n >= 100)
        n -= 100;
    while (n >= 10) {
        n -= 10;
        tens++;
    }
    out[0] = (char)('0' + tens);
    out[1] = (char)('0' + n);
    out[2] = 0;
}

/* "TRACK NN" and a terminator, written byte by byte (no string copy, so no library call in the module). */
static inline void track_text_label(char out[9], uint32_t track)
{
    char number[3];
    track_text_number(number, track);
    out[0] = 'T';
    out[1] = 'R';
    out[2] = 'A';
    out[3] = 'C';
    out[4] = 'K';
    out[5] = ' ';
    out[6] = number[0];
    out[7] = number[1];
    out[8] = 0;
}

#define TRACK_TEXT_LINE_MAX (4 + TRACK_NAME_MAX + 1) /* "NN  ", the name and a terminator */

/* The line that says which track is selected: "NN  NAME", or "TRACK NN" for a track with no name. */
static inline void track_text_line(char out[TRACK_TEXT_LINE_MAX], uint32_t track, const char *name)
{
    if (!name[0]) {
        track_text_label(out, track);
        return;
    }
    track_text_number(out, track);
    out[2] = ' ';
    out[3] = ' ';
    uint32_t at = 4;
    while (*name && at < TRACK_TEXT_LINE_MAX - 1)
        out[at++] = *name++;
    out[at] = 0;
}

#endif
