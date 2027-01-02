/* snapshot_words: see snapshot_words.h. */
#include "snapshot_words.h"

#include <dk/core/status.h>
#include <dk/core/text.h>
#include <dk/design/screen_icons.h>

#include "../snapshot/saved_place.h"

const char *snapshot_words_refusal(int32_t status)
{
    static const struct {
        int32_t status;
        const char *words;
    } refusals[] = {
        {DK_E_SET_OFF, "SAVE PROJECT FIRST"},
        {DK_E_SET_FULL, "PROJECT FULL"},
        {DK_E_DECL_FULL, "TOO MANY KNOBS"},
        {DK_E_STATE, "STOP RECORDING FIRST"},
        {DK_E_NOMEM, "NO MEMORY"},
        {DK_E_BUSY, "BUSY, TRY AGAIN"},
        {DK_E_SET_VALUE, "CANNOT READ"},
    };
    for (uint32_t i = 0; i < sizeof refusals / sizeof refusals[0]; i++)
        if (refusals[i].status == status)
            return refusals[i].words;
    return "CANNOT DO THAT";
}

static uint32_t add_number(char *out, uint32_t cap, uint32_t n, uint32_t value)
{
    char number[12];
    dk_text_utoa(number, value);
    return dk_text_append(out, cap, n, number);
}

static void begin(header_line *out, const dk_glyph *icon)
{
    out->icon = icon;
    out->words[0] = 0;
    out->right[0] = 0;
}

/* "SNAPSHOT 3" and `after`. */
static void of_slot(header_line *out, uint8_t slot, const char *after)
{
    uint32_t n = dk_text_append(out->words, sizeof out->words, 0, "SNAPSHOT ");
    n = add_number(out->words, sizeof out->words, n, slot);
    dk_text_append(out->words, sizeof out->words, n, after);
}

/* "EDIT 3: " */
static uint32_t of_edit(header_line *out, uint8_t slot)
{
    uint32_t n = dk_text_append(out->words, sizeof out->words, 0, "EDIT ");
    n = add_number(out->words, sizeof out->words, n, slot);
    return dk_text_append(out->words, sizeof out->words, n, ": ");
}

void snapshot_words_warn(const char *words, header_line *out)
{
    begin(out, &dk_screen_icon_warn);
    dk_text_copy(out->words, sizeof out->words, words);
}

void snapshot_words_answer(const snapshots_answer *answer, header_line *out)
{
    begin(out, 0);
    if (answer->said == SNAPSHOTS_REFUSED) {
        snapshot_words_warn(snapshot_words_refusal(answer->status), out);
    } else if (answer->said == SNAPSHOTS_EMPTY) {
        of_slot(out, answer->slot, " EMPTY");
    } else if (answer->said == SNAPSHOTS_BROKEN) {
        out->icon = &dk_screen_icon_warn;
        of_slot(out, answer->slot, ": CANNOT READ");
    } else if (answer->said == SNAPSHOTS_OFF) {
        of_slot(out, answer->slot, " OFF");
    } else if (!answer->missing) {
        of_slot(out, answer->slot, " ON");
    } else {
        out->icon = &dk_screen_icon_warn;
        const uint32_t n = add_number(out->words, sizeof out->words, 0, answer->missing);
        dk_text_append(out->words, sizeof out->words, n,
                       answer->missing == 1 ? " KNOB NOT LOADED" : " KNOBS NOT LOADED");
    }
}

void snapshot_words_max(uint8_t slot, header_line *out)
{
    begin(out, &dk_screen_icon_warn);
    const uint32_t n = of_edit(out, slot);
    dk_text_append(out->words, sizeof out->words, n, "MAX 48 KNOBS");
}

void snapshot_words_change(const char *did, uint8_t slot, int32_t status, char *out, uint32_t cap)
{
    const int on = status == SAVED_PLACE_STILL_ON;
    if (status != 0 && !on) {
        dk_text_copy(out, cap, snapshot_words_refusal(status));
        return;
    }
    uint32_t n = dk_text_append(out, cap, 0, on ? "" : did);
    n = dk_text_append(out, cap, n, on ? "SNAPSHOT " : " SNAPSHOT ");
    n = add_number(out, cap, n, slot);
    if (on)
        dk_text_append(out, cap, n, " STILL ON");
}

void snapshot_words_saved(uint8_t slot, int empty, header_line *out)
{
    begin(out, empty ? 0 : &dk_screen_icon_tick);
    of_slot(out, slot, empty ? " EMPTY" : " SAVED");
}

/* "GO TO A01": bank A to H, pattern 1 to 16. */
static void go_to(header_line *out, uint8_t slot, uint8_t pattern)
{
    begin(out, &dk_screen_icon_warn);
    uint32_t n = of_edit(out, slot);
    n = dk_text_append(out->words, sizeof out->words, n, "GO TO ");
    const uint32_t number = pattern % 16u + 1u;
    const char bank[3] = {(char)('A' + pattern / 16u), number < 10u ? '0' : 0, 0};
    n = dk_text_append(out->words, sizeof out->words, n, bank);
    add_number(out->words, sizeof out->words, n, number);
}

void snapshot_words_edit(const snapshot_words_edit_line *edit, header_line *out)
{
    if (edit->away) {
        go_to(out, edit->slot, edit->pattern);
        return;
    }
    const uint32_t knobs = edit->knobs;
    begin(out, 0);
    if (edit->quiet && knobs && !edit->recording) {
        dk_text_copy(out->words, sizeof out->words, "YES: SAVE");
        dk_text_copy(out->right, sizeof out->right, "NO: CANCEL");
        return;
    }
    uint32_t n = of_edit(out, edit->slot);
    if (edit->recording) {
        out->icon = &dk_screen_icon_warn;
        dk_text_append(out->words, sizeof out->words, n, "RECORDING");
        return;
    }
    if (!knobs) {
        out->icon = &dk_screen_icon_move;
        dk_text_append(out->words, sizeof out->words, n, "TURN KNOBS");
        return;
    }
    n = add_number(out->words, sizeof out->words, n, knobs);
    dk_text_append(out->words, sizeof out->words, n, knobs == 1 ? " KNOB" : " KNOBS");
    dk_text_copy(out->right, sizeof out->right, "YES: SAVE");
}
