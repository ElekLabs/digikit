/* digikit/track-solo: hold NO and press a track key to solo that track; press it again to unsolo. `init` opens the sequencer service; the action `solo` and its default keys are the
 * const tables below (the shortcuts service binds them when the module loads). Every press changes `solo` and sends its skip mask to the sequencer service, which silences the trigs of the other tracks. Unloading the module
 * releases the tracks (the service lifts the module's claim). The soloed tracks are not kept across a reload of either service. */

#include <dk/core/module.h>
#include <dk/platform/actions.h>
#include <dk/platform/bindings.h>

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
    return dk_sequencer_open(ctx, &sequencer);
}

/* Hold NO and press any track key of the device: the index is the track. */
const dk_action_def dk_module_actions[] = {
    {.size = sizeof(dk_action_def),
     .id = "solo",
     .label = "Solo track",
     .kind = DK_ACTION_TRIGGER,
     .on = on_solo},
};
const uint32_t dk_module_actions_count = sizeof dk_module_actions / sizeof dk_module_actions[0];

const dk_binding_def dk_module_bindings[] = {
    {.size = sizeof(dk_binding_def),
     .target = "solo",
     .source = DK_SOURCE_KEY,
     .code.key = {.hold = DK_KEY_NO, .press = DK_KEYGROUP_TRACK}},
};
const uint32_t dk_module_bindings_count = sizeof dk_module_bindings / sizeof dk_module_bindings[0];

const dk_module_def dk_module = {.init = init};
