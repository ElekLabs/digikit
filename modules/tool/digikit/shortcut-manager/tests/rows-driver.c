/* Host driver for the text of the page's rows: key_text.c and shortcut_list.c. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/shared/keys.h>

#include "../src/c/key_text.h"
#include "../src/c/shortcut_list.h"

/* The numbers of dk_module_ctx_device. */
enum { DIGITAKT_II = 1, DIGITONE_II = 2, SYNTAKT = 3 };

static void keys_read_on(uint32_t device, uint32_t hold, uint32_t press, uint32_t count,
                         const char *want)
{
    char out[KEY_TEXT_BYTES];
    dk_line_text t = dk_line_text_make(out, sizeof out);
    key_text_add(&t, device, hold, press, count);
    assert(strcmp(out, want) == 0);
}

static void keys_read(uint32_t hold, uint32_t press, uint32_t count, const char *want)
{
    keys_read_on(DIGITAKT_II, hold, press, count, want);
}

/* A key reads as the panel of the device prints it (devices/<device>.toml [input.key_labels]). */
static void panel_names(void)
{
    keys_read_on(DIGITAKT_II, DK_KEY_FUNC, DK_KEY_SRC, 1, "FUNC+SRC");
    keys_read_on(DIGITONE_II, DK_KEY_FUNC, DK_KEY_SRC, 1, "FUNC+SYN");
    keys_read_on(SYNTAKT, DK_KEY_FUNC, DK_KEY_SRC, 1, "FUNC+SYN");
    keys_read_on(DIGITONE_II, DK_KEY_SRC, DK_KEY_FLTR, 1, "SYN+FLTR");
}

static void key_texts(void)
{
    keys_read(DK_KEY_FUNC, DK_KEY_LEFT, 1, "FUNC+LEFT");
    keys_read(DK_KEY_TRK, DK_KEY_TRIG1, 16, "TRK+TRIG 1-16");
    keys_read(DK_KEY_FUNC, DK_KEY_ENC1, 8, "FUNC+ENC1-8");
    keys_read(DK_KEY_FUNC, DK_KEY_YES, 3, "FUNC+YES-NO");
    keys_read(0, DK_KEY_PLAY, 1, "PLAY");
    keys_read(0, 0, 0, "");
}

static shortcut_list list;

static void add(uint32_t module, uint32_t marks)
{
    dk_shortcut_entry *e = &list.entry[list.count];
    memset(e, 0, sizeof *e);
    e->module = module;
    e->action = ++list.count;
    e->marks = (uint8_t)marks;
}

static void modules_are_runs(void)
{
    static const uint32_t modules[5] = {7, 7, 3, 9, 9};
    uint32_t first = 0;
    list.count = 0;
    assert(shortcut_list_modules(&list) == 0);
    assert(shortcut_list_span(&list, 0, &first) == 0);
    assert(shortcut_list_module(&list, 7) == -1);
    for (int i = 0; i < 5; i++)
        add(modules[i], 0);
    assert(shortcut_list_modules(&list) == 3);
    assert(shortcut_list_span(&list, 0, &first) == 2 && first == 0);
    assert(shortcut_list_span(&list, 1, &first) == 1 && first == 2);
    assert(shortcut_list_span(&list, 2, &first) == 2 && first == 3);
    assert(shortcut_list_span(&list, 3, &first) == 0);
    for (uint32_t i = 0; i < 5; i++) {
        const int32_t k = shortcut_list_module(&list, modules[i]);
        const uint32_t n = shortcut_list_span(&list, (uint32_t)k, &first);
        assert(i >= first && i < first + n);
        assert(shortcut_list_find(&list, modules[i], i + 1) == (int32_t)i);
    }
    assert(shortcut_list_find(&list, 7, 3) == -1);
}

static void mark_is(uint32_t marks, char want)
{
    shortcuts_screen_row row;
    list.count = 0;
    add(1, marks);
    shortcut_list_action_row(&list, 0, &row);
    assert(row.mark == want);
}

/* A row shows the first mark that the user must see. */
static void marks_in_order(void)
{
    mark_is(0, 0);
    mark_is(DK_SHORTCUT_CLASH, '!');
    mark_is(DK_SHORTCUT_NO_ROOM, '!');
    mark_is(DK_SHORTCUT_STOCK, '*');
    mark_is(DK_SHORTCUT_PAGE_ONLY, 'P');
    mark_is(DK_SHORTCUT_CHANGED, '+');
    mark_is(DK_SHORTCUT_PAGE_ONLY | DK_SHORTCUT_CHANGED, 'P');
    mark_is(DK_SHORTCUT_PAGE_ONLY | DK_SHORTCUT_CHANGED | DK_SHORTCUT_STOCK, '*');
    mark_is(DK_SHORTCUT_PAGE_ONLY | DK_SHORTCUT_STOCK | DK_SHORTCUT_CLASH, '!');
}

int main(void)
{
    key_texts();
    panel_names();
    modules_are_runs();
    marks_in_order();
    return 0;
}
