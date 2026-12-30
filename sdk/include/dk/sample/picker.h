/**
 * @file dk/sample/picker.h
 *
 * The sample picker lets the user load a sample into the sample pool of a sampler machine.
 *
 * Use it when your machine selects a sample by slot number (<dk/sample/pool.h>). You give your sample pool, file, screen and settings handles, and a function that sets the slot of your machine.
 * Call `dk_sample_picker_init` in `init`, `dk_sample_picker_open_pool` when the user clicks the sample knob, and `dk_sample_picker_fini` in `fini`.
 *
 * The picker is source code in the SDK: the module build links it into your module. Limits: a pool has at most 16 slots, and a module has one picker. The picker cannot write a parameter: your function does that.
 * The picker uses the chooser of your module. Do not use <dk/chooser/chooser.h> in the same module.
 */
#ifndef DK_SAMPLE_PICKER_H
#define DK_SAMPLE_PICKER_H
/* For maintainers: the source is sdk/src/sample/picker.c, the chooser (<dk/chooser/chooser.h>) filled with the pool (design: docs/design/sample-picker.md, docs/design/ui-rules.md).
   When the stock firmware resets the borrowed sample memory, the runtime reloads the entries from their paths (runtime/core/sdk/src/sample_tracks.rs, Core::lost); the picker does nothing for it. */
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/platform/files.h>
#include <dk/platform/settings.h>
#include <dk/platform/ui.h>

/** Your function that sets the slot of your machine. The picker calls it in the UI task, after its screens close, when the user selects a slot with a sample. It also calls it when the user loads a file into a slot. The sample can still be loading. */
typedef void dk_sample_picker_pick_fn(void *arg, int32_t index);

/**
 * Sets up the picker. Call it in `init`.
 *
 * When `settings` is not NULL, the picker saves the path of each file that it loads in your settings (keys "pool.0" to "pool.15"). This call also restores the pool. It loads each saved file and empties the other slots.
 * So the picker does not save a sample that your module sets with `dk_sample_pool_set`. With the `project` service, the settings are for each project: a project change loads your module again.
 *
 * When a path cannot be saved, the slot keeps its sample only until the module is loaded again. A full settings store shows "SETTINGS FULL". When the user clears a slot and the change cannot be saved, the old sample comes back at the next load of the module.
 * @param pool your sample pool, from `dk_sample_pool_open`
 * @param files your file handle, from `dk_files_open`
 * @param ui your screen handle, from `dk_ui_open`
 * @param settings your settings, from `dk_settings_open`, or NULL to save nothing
 * @return `DK_OK`, or `DK_E_MISSING` when `pool`, `files` or `ui` is NULL; then the picker does nothing
 */
int32_t dk_sample_picker_init(dk_sample_pool *pool, dk_files *files, dk_ui *ui,
                              dk_settings *settings);
/**
 * Sets up the picker for a pool with fewer than 16 slots. The list and the saved paths have only these slots. All else is as `dk_sample_picker_init`.
 * @param pool your sample pool
 * @param files your file handle
 * @param ui your screen handle
 * @param settings your settings, or NULL
 * @param slots the number of slots, 1 to 16
 * @return as `dk_sample_picker_init`, or `DK_E_RANGE` when `slots` is not 1 to 16
 */
int32_t dk_sample_picker_init_slots(dk_sample_pool *pool, dk_files *files, dk_ui *ui,
                                    dk_settings *settings, uint32_t slots);
/**
 * Opens the list of slots on top of the machine page. Call it from the UI task. It does nothing when `init` did not succeed. When the list cannot open, the screen shows "SMP NOT SET".
 *
 * Each row shows the slot number, the name, mono or stereo, and the length or the state. An empty slot shows "-".
 * - YES on a slot with a sample (queued, loading or ready) selects the slot and closes the picker.
 * - YES on an empty slot, or on a slot with an error, opens the file browser for the samples. For a slot with a file, the browser starts at that file.
 * - YES on a file loads it into the slot, selects the slot and closes the picker. It replaces the sample in the slot.
 * - RIGHT on a slot shows REPLACE (not for an empty slot), CLEAR and INFO. RIGHT on a file shows SELECT and INFO.
 * - NO goes up one folder, then back to the list, then closes the picker.
 *
 * When the load of a file is refused at once, the picker closes and shows the reason in a "SAMPLES" message. It does not call `pick`.
 * When the load fails later, a "LOAD FAILED" message shows the reason one time.
 * @param current the slot of your machine now, 0 to 15; the list marks it and puts the cursor on it. -1 for none
 * @param pick your function, or NULL to only load files
 * @param arg given to `pick`; it must stay valid until `pick` runs, so use static or module memory
 */
void dk_sample_picker_open_pool(int32_t current, dk_sample_picker_pick_fn *pick, void *arg);
/** Stops the picker: its screen, its timer and its file listing. Call it in `fini`. */
void dk_sample_picker_fini(void);
#endif
