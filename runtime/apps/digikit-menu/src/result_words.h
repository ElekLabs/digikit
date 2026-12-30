/* result_words.h: the words the menu has for the runtime's results. Hand-written. */
#ifndef RESULT_WORDS_H
#define RESULT_WORDS_H
#include <stdint.h>
#include "text_builder.h"

/* Pools the runtime reports at a time: a page of dkrt_capacity. */
#define POOL_PAGE 8

/* The short text of a runtime result code, ERROR n for one without. */
void status_text(txt *t, int32_t code);
/* What the boot said of a module (DkrtBootInfo's states, results, needs and detail). */
void result_text(txt *t, uint32_t state, int32_t code, const uint8_t *needs,
                 const uint32_t *detail);
void safe_reason(txt *t, uint32_t reason);

#endif
