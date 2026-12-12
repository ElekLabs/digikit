/* digikit/track-solo: hold NO and press a track key to solo that track; press it again to unsolo. `init` opens the shortcuts and the sequencer services and binds the action
 * `solo` (declared in module.toml). Every press changes `solo` and sends its skip mask to the sequencer service, which silences the trigs of the other tracks. Unloading the module
 * releases the tracks (the service lifts the module's claim). The soloed tracks are not kept across a reload of either service. */

#include <dk/core/module.h>
#include <dk/platform/shortcuts.h>

#include "module_ids.h"
#include "solo.h"

static dk_sequencer *sequencer;

/* The action's `on`, in the UI task: `index` is the place of the pressed key among the track keys, which is the track. */
static void on_solo(void *arg, uint32_t index)
{
    (void)arg;
    solo_toggle(index);
    (void)dk_sequencer_skip_tracks(sequencer, solo_skip_mask());
}

static int32_t init(dk_module_ctx *ctx)
{
    solo_init(dk_device_track_count());
    int32_t r = dk_sequencer_open(ctx, &sequencer);
    if (r != DK_OK)
        return r;
    dk_shortcuts *shortcuts = 0;
    r = dk_shortcuts_open(ctx, &shortcuts);
    if (r != DK_OK)
        return r;
    return dk_shortcuts_bind(shortcuts, &DK_SHORTCUT_SOLO, on_solo, 0, 0);
}

const dk_module_def dk_module = {.init = init};
