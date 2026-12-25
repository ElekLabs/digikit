/* say.h: what the menu says to the user. Hand-written. */
#ifndef SAY_H
#define SAY_H
#include <stdint.h>
#include <dk/platform/ui.h>

/* Says `title` and `text`: a message the user dismisses when `done` is 0, a question whose answer goes to `done` otherwise. */
void say(const char *title, const char *text, dk_ui_confirm_fn *done);
/* A message titled `what` with the words of the result `code`. */
void fail_text(const char *what, int32_t code);

#endif
