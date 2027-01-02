/**
 * @file dk/core/text.h
 *
 * The text functions copy, join and format short texts without a C library.
 *
 * Use them to make the text of a row or a message. A function that writes text takes the buffer size, with the NUL, and ends the text with a NUL.
 * Exceptions are the number functions, which need the buffer size that each one states.
 */
#ifndef DK_TEXT_H
#define DK_TEXT_H
/* For maintainers: the system package serves the functions as imports (runtime/apps/ui-components/src/text.c), except `dk_text_equal`, `dk_text_itoa`, `dk_text_size` and `dk_text_secs`, which the module build links into the module that calls them (sdk/src/core/text.c). `dk_text_trunc` follows the rule of core/digikit-menu. */
#include <stdint.h>

/** Returns the number of bytes before the NUL. */
uint32_t dk_text_len(const char *s);
/** Copies `s` into `out`, cut to `cap - 1` bytes. With `cap` 0 it writes nothing. */
void dk_text_copy(char *out, uint32_t cap, const char *s);
/** Returns 1 when both texts have the same bytes, else 0. */
int dk_text_equal(const char *a, const char *b);
/** Adds `s` at `out[n]`, cut to fit `cap`, and returns the new length. `n` is the length of the text, below `cap`. With `cap` 0 it returns 0. */
uint32_t dk_text_append(char *out, uint32_t cap, uint32_t n, const char *s);
/** Writes `a` then `b` into `out`, cut to `cap - 1` bytes. `out` can be `a`, but not `b`. */
void dk_text_cat(char *out, uint32_t cap, const char *a, const char *b);

/** Writes `v` in decimal into `out`, which holds 11 bytes or more, and returns the length. */
uint32_t dk_text_utoa(char *out, uint32_t v);
/** Writes `v` in decimal, with "-" when negative, into `out`, which holds 12 bytes or more, and returns the length. */
uint32_t dk_text_itoa(char *out, int32_t v);

/** Writes `name` cut to `max` characters into `out`, which holds `max + 1` bytes: the start, "~" and the end. */
void dk_text_trunc(char *out, const char *name, uint32_t max);
/** Writes a file size, for example "92K" (KiB, rounded up, to 999K) or "1.2M", into `out`, which holds 8 bytes. */
void dk_text_size(char *out, uint32_t bytes);
/** Writes the length of a sample, for example "1.2s", or "123s" from 100 s, at most "9999s", into `out`, which holds 8 bytes. `rate` is in Hz; 0 gives "0.0s". */
void dk_text_secs(char *out, uint32_t frames, uint32_t rate);
#endif
