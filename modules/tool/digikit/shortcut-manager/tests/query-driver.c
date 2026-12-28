/* Host driver for the pure parts of the Workbench queries: shortcut_query over a made-up device, and save_refusal. Aborts on the first failed check. */
#undef NDEBUG
#include <assert.h>
#include <string.h>

#include <dk/core/status.h>
#include <dk/shared/keys.h>

#include "../src/c/save_refusal.h"
#include "../src/c/shortcut_query.h"

/* A device without the key SONG, whose first two groups are the trig keys and whose third is absent. */
static int32_t device(uint32_t hold, uint32_t press, dk_shortcut_check *out)
{
    assert(hold != press);
    memset(out, 0, sizeof *out);
    out->press = (uint16_t)press;
    out->press_count = 1;
    if (press == DK_KEYGROUP_TRACK || press == DK_KEYGROUP_TRIG) {
        out->press = DK_KEY_TRIG1;
        out->press_count = 16;
    } else if (press == DK_KEYGROUP_PAGE) {
        out->press = DK_KEY_PAGE_TRIG;
        out->press_count = 6;
    } else if (press == DK_KEY_SONG || press > DK_KEYGROUP_BASE) {
        out->flags = DK_SHORTCUT_CAPTURE_INACTIVE;
    }
    return 0;
}

static void text_is_cut_and_ended(void)
{
    char out[4];
    const char full[3] = {'a', 'b', 'c'};
    assert(shortcut_query_text(out, sizeof out, "abcdef", 7) == 3 && strcmp(out, "abc") == 0);
    assert(shortcut_query_text(out, sizeof out, full, sizeof full) == 3 && strcmp(out, "abc") == 0);
    assert(shortcut_query_text(out, sizeof out, "a", 2) == 1 && strcmp(out, "a") == 0);
}

static void keys_of_the_device_in_pages(void)
{
    shortcut_key k[16];
    uint32_t next, first = 0, all = 0, groups = 0;
    do {
        const uint32_t n = shortcut_query_keys(device, first, k, 16, &next);
        for (uint32_t i = 0; i < n; i++) {
            assert(k[i].code != DK_KEY_SONG && k[i].press);
            assert(k[i].hold == (k[i].code < DK_KEYGROUP_BASE));
            groups += k[i].code > DK_KEYGROUP_BASE;
        }
        assert(!next || next == first + 16);
        all += n;
        first = next;
    } while (first);
    /* every key but SONG, the first of the two equal groups, and the page group */
    assert(all == DK_KEY_COUNT - 1 + 2 && groups == 2);
    assert(shortcut_query_keys(device, all, k, 16, &next) == 0 && next == 0);
}

static void the_code_of_keys(void)
{
    assert(shortcut_query_code(device, DK_KEY_YES, 1) == DK_KEY_YES);
    assert(shortcut_query_code(device, DK_KEY_TRIG1, 16) == DK_KEYGROUP_TRACK);
    assert(shortcut_query_code(device, DK_KEY_PAGE_TRIG, 6) == DK_KEYGROUP_PAGE);
    assert(shortcut_query_code(device, DK_KEY_TRIG1, 8) == 0);
}

static void reasons_of_a_refusal(void)
{
    assert(save_refusal(DK_E_NOT_FOUND) == SAVE_REFUSAL_MODULE_GONE);
    assert(save_refusal(DK_E_SET_PARTIAL) == SAVE_REFUSAL_NOT_IN_THIS_PROJECT);
    assert(save_refusal(DK_E_CONTRACT) == SAVE_REFUSAL_WRONG_KEYS);
    assert(save_refusal(DK_E_BUSY) == SAVE_REFUSAL_TRY_AGAIN);
}

int main(void)
{
    text_is_cut_and_ended();
    keys_of_the_device_in_pages();
    the_code_of_keys();
    reasons_of_a_refusal();
    return 0;
}
