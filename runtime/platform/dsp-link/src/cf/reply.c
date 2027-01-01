#include "reply.h"

#include <dk/platform/reply_words.h>

unsigned int dl_reply_word(const volatile void *rec, unsigned int w)
{
    return dk_reply_word(rec, w);
}
