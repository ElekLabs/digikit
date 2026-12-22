/* The scroll position of a read-only text page (DK_UI_TEXT_PAGE): one owner object per page, the Rust `TextPage` of dkrt-ui-views (the behaviour is the ScrollView of dkcontrols). menu.c gives
   each text page one, menu_list.c asks it for the first row and which events are its. The C ABI is src/rs/src/text_page_seams.rs, the same file on the device and in the host test. */
#ifndef DK_UI_TEXT_PAGE_H
#define DK_UI_TEXT_PAGE_H
#include <stdint.h>

/* What the page did with an event (TextStep): not its own, moved, taken with nothing moved. */
enum { UI_TEXT_UNHANDLED = 0, UI_TEXT_MOVED = 1, UI_TEXT_CONSUMED = 2 };

/* The bytes one page takes; `ui_text_page_init` makes the page in `n` bytes (4-aligned) of that size, at its top and with no rows. */
uint32_t ui_text_page_size(void);
void ui_text_page_init(void *page);
/* The page is `count` rows and the screen holds `fit`: the top stays, kept valid. Safe on every draw. */
void ui_text_page_rows(void *page, uint32_t count, uint32_t fit);
void ui_text_page_to_top(void *page);
uint32_t ui_text_page_top(const void *page);
/* A firmware key (`key` the logical key, `flags` the event's flag word) and a turn of the level encoder, at the block clock reading `now`. */
uint32_t ui_text_page_key(void *page, uint32_t now, uint32_t key, uint32_t flags);
uint32_t ui_text_page_turn(void *page, uint32_t now, int32_t delta, uint32_t coarse);

#endif
