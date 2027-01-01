/** @file
 * Digikit words in the reply record of the DSP. Each word is the lowest byte of four samples of a row (`[dsp.reply]`). */
#ifndef DK_PLATFORM_REPLY_WORDS_H
#define DK_PLATFORM_REPLY_WORDS_H

#include <dk/platform/gen/reply_words.h>

/** Read word `w` of the rows of the record copy at `rec`. */
static inline unsigned int dk_reply_word(const volatile void *rec, unsigned int w)
{
    const volatile unsigned char *b = (const volatile unsigned char *)rec + DK_REPLY_BYTE(w, 0u);
    return (unsigned int)b[0] | ((unsigned int)b[DK_REPLY_SAMPLE_BYTES] << 8) |
           ((unsigned int)b[2u * DK_REPLY_SAMPLE_BYTES] << 16) |
           ((unsigned int)b[3u * DK_REPLY_SAMPLE_BYTES] << 24);
}

#endif
