/* The layout of the three structs that the view pool shares with C (view_pool.h, <dk/platform/ui.h>, <dk/platform/input_event.h>): the size and the offset of each field, for tests/view_layout.rs
   to compare with the Rust types of dkrt-ui-views. Field 0 is the size; fields 1 and up are the offsets in the order of the declaration. */
#include <stddef.h>
#include <stdint.h>
#include "../../../src/view_pool.h"

size_t lay_desc(int field)
{
    switch (field) {
    case 0:
        return sizeof(dk_ui_view_desc);
    case 1:
        return offsetof(dk_ui_view_desc, size);
    case 2:
        return offsetof(dk_ui_view_desc, id);
    case 3:
        return offsetof(dk_ui_view_desc, flags);
    case 4:
        return offsetof(dk_ui_view_desc, draw);
    case 5:
        return offsetof(dk_ui_view_desc, input);
    case 6:
        return offsetof(dk_ui_view_desc, closed);
    case 7:
        return offsetof(dk_ui_view_desc, arg);
    case 8:
        return offsetof(dk_ui_view_desc, tick);
    default:
        return offsetof(dk_ui_view_desc, tick_ms);
    }
}

size_t lay_event(int field)
{
    switch (field) {
    case 0:
        return sizeof(dk_input_event);
    case 1:
        return offsetof(dk_input_event, kind);
    case 2:
        return offsetof(dk_input_event, control);
    case 3:
        return offsetof(dk_input_event, flags);
    case 4:
        return offsetof(dk_input_event, delta);
    default:
        return offsetof(dk_input_event, coarse);
    }
}

size_t lay_firmware(int field)
{
    switch (field) {
    case 0:
        return sizeof(ui_view_fw);
    case 1:
        return offsetof(ui_view_fw, fw);
    case 2:
        return offsetof(ui_view_fw, poll_start);
    case 3:
        return offsetof(ui_view_fw, push);
    case 4:
        return offsetof(ui_view_fw, close);
    case 5:
        return offsetof(ui_view_fw, invalidate);
    case 6:
        return offsetof(ui_view_fw, emit);
    case 7:
        return offsetof(ui_view_fw, key_new_down);
    case 8:
        return offsetof(ui_view_fw, key_claim);
    case 9:
        return offsetof(ui_view_fw, key_unwind);
    case 10:
        return offsetof(ui_view_fw, key_down);
    case 11:
        return offsetof(ui_view_fw, enter);
    case 12:
        return offsetof(ui_view_fw, leave);
    default:
        return offsetof(ui_view_fw, top_view);
    }
}

size_t lay_top_page(int field)
{
    switch (field) {
    case 0:
        return sizeof(ui_top_page);
    case 1:
        return offsetof(ui_top_page, owner);
    case 2:
        return offsetof(ui_top_page, id);
    case 3:
        return offsetof(ui_top_page, chords);
    case 4:
        return offsetof(ui_top_page, chord_count);
    default:
        return offsetof(ui_top_page, modal);
    }
}
