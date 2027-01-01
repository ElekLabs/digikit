/* snapshot_clipboard: see snapshot_clipboard.h. */
#include "snapshot_clipboard.h"

int snapshot_clipboard_copy(snapshot_clipboard *clipboard, const knob_list *knobs)
{
    if (!knobs->count)
        return 0;
    knob_list_clear(&clipboard->knobs);
    for (int i = 0; i < knobs->count; i++)
        knob_list_put(&clipboard->knobs, &knobs->knobs[i], SNAPSHOT_KNOBS);
    return 1;
}

int snapshot_clipboard_full(const snapshot_clipboard *clipboard)
{
    return clipboard->knobs.count > 0;
}
