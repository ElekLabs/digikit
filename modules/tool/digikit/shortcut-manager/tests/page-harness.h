/* What the drivers of the page share: the module's state (shortcut_page.c) and its lists (page_lists.c) over the fake service and list (fake.h), fed the events a view gets and
 * ticked as the view ticks, and what a test reads of them. A failed check aborts. */
#ifndef SHORTCUT_PAGE_HARNESS_H
#define SHORTCUT_PAGE_HARNESS_H
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/status.h>
#include <dk/shared/keys.h>

#include "../src/c/page_lists.h"
#include "fake.h"

static shortcut_page page;
static page_lists lists;

static inline void open_page(void)
{
    shortcut_page_open(&page, &fake_effects, 1);
    page_lists_open(&lists, 0, &page);
}

static inline void sample(void)
{
    fake_sample();
    open_page();
}

static inline void tick(void)
{
    if (shortcut_page_poll(&page))
        page_lists_follow(&lists, &page);
}

static inline int event(uint32_t kind, uint32_t control, uint32_t flags)
{
    const dk_input_event e = {kind, control, flags, 0, 0};
    const int what = page_lists_key(&lists, &page, &e);
    tick();
    return what;
}

static inline int press(uint32_t key)
{
    return event(DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN);
}

static inline int release(uint32_t key)
{
    return event(DK_INPUT_KEY, key, DK_INPUT_FLAG_TAP);
}

/* A key pressed and released; the answer to the release. */
static inline int tap(uint32_t key)
{
    press(key);
    return release(key);
}

static inline int func_tap(uint32_t key)
{
    event(DK_INPUT_KEY, key, DK_INPUT_FLAG_DOWN | DK_INPUT_FLAG_FUNC);
    return event(DK_INPUT_KEY, key, DK_INPUT_FLAG_TAP | DK_INPUT_FLAG_FUNC);
}

static inline uint32_t count(void)
{
    return shortcut_page_count(&page, shortcut_page_view(&page));
}

static inline uint32_t cursor(void)
{
    return page_lists_row(&lists, &page);
}

static inline shortcuts_screen_row row(uint32_t n)
{
    shortcuts_screen_row r;
    shortcut_page_row(&page, n, &r);
    return r;
}

static inline int32_t row_named(const char *name)
{
    for (uint32_t i = 0; i < count(); i++)
        if (strcmp(row(i).name, name) == 0)
            return (int32_t)i;
    return -1;
}

static inline void title_is(const char *want)
{
    char line[SHORTCUT_LINE_BYTES];
    shortcut_page_title(&page, line);
    assert(strcmp(line, want) == 0);
}

static inline void note_is(const char *want)
{
    char line[SHORTCUT_LINE_BYTES];
    shortcut_page_note(&page, line);
    assert(strcmp(line, want) == 0);
}

static inline void keys_are(const char *name, const char *keys)
{
    const int32_t at = row_named(name);
    assert(at >= 0);
    assert(strcmp(row((uint32_t)at).keys, keys) == 0);
}

static inline void move_to(uint32_t at)
{
    while (cursor() < at)
        press(DK_KEY_DOWN);
    assert(cursor() == at);
}

/* The cursor on the module `name` of the first level, and that module open. */
static inline void open_module(const char *name)
{
    const int32_t at = row_named(name);
    assert(page.level == SHORTCUT_MODULES && at >= 0);
    move_to((uint32_t)at);
    tap(DK_KEY_YES);
    assert(page.level == SHORTCUT_ACTIONS);
}

/* The module of the action `name` open and the cursor on it. */
static inline void on(const char *name)
{
    if (page.level == SHORTCUT_MODULES)
        open_module(strstr(name, "TRACK") && !strstr(name, "LFO") && !strstr(name, "MUTE")
                        ? "TRACK MANAGER"
                    : strstr(name, "MANTRA") || strstr(name, "MUTE") ? "MANTRA"
                                                                     : "LFO");
    const int32_t at = row_named(name);
    assert(at >= 0);
    move_to((uint32_t)at);
}

static inline void module_is(uint32_t at, const char *name, const char *actions, char mark)
{
    const shortcuts_screen_row r = row(at);
    assert(strcmp(r.name, name) == 0);
    assert(strcmp(r.keys, actions) == 0);
    assert(r.mark == mark);
}

#endif
