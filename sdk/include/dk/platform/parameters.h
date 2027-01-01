/**
 * @file dk/platform/parameters.h
 *
 * Find, read and set any parameter of a loaded module: a machine knob or an effect knob.
 *
 * A parameter is named by the id of its module and its own id, not by its place, so it stays right after a reload. The calls are the `dk_param_*` of
 * <dk/runtime/gen/imports.h>.
 *
 *   dk_param_id decay;
 *   if (dk_param_find("<author/name>", "decay", &decay) == DK_OK) {
 *       int32_t now;
 *       dk_param_get(decay, track, &now);
 *       dk_param_set(decay, track, 64 << 8);     // knob steps, limited to the knob's range
 *   }
 *
 * Use them in the `on_click` function of a parameter, in a list that this function opens, or anywhere else in the UI task.
 *
 * Limits: the calls work only in the UI task. On a device with analog tracks, only its digital tracks can be read and set, and no effect value. */
#ifndef DK_PARAMETERS_H
#define DK_PARAMETERS_H
/* For maintainers: see docs/design/parameter-access.md. */
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/runtime/gen/imports.h>

/** A parameter. */
struct dk_param_id {
    uint32_t module; /**< the number of the module's id */
    uint32_t item;   /**< the number of the parameter's id */
};

#define DK_PARAM_SCOPE_TRACK 1 /**< `scope`: one value for each track */
#define DK_PARAM_SCOPE_KIT 2   /**< `scope`: one value for the kit (an effect knob) */
#define DK_PARAM_SCOPE_MODULE                                                                      \
    3 /**< `scope`: one value of a module, on no track (a setting with a word) */
#define DK_PARAM_INFO_NO_LFO 2 /**< `flags`: an LFO may not move it */
#define DK_PARAM_INFO_CHOICE 4 /**< `flags`: a choice (a list or a picker), not a number */

/** What `dk_param_info` tells of a parameter. Values are raw: the knob value times 256. */
struct dk_param_info_t {
    char label[32];       /**< ended by NUL when shorter */
    char short_label[16]; /**< ended by NUL when shorter */
    int32_t min;          /**< the smallest value */
    int32_t max;          /**< the largest value */
    int32_t def;          /**< the default */
    uint8_t scope;        /**< a `DK_PARAM_SCOPE_*` */
    uint8_t flags;        /**< `DK_PARAM_INFO_NO_LFO` and `DK_PARAM_INFO_CHOICE`, or 0 */
    uint8_t reserved[2];  /**< 0 */
};

_Static_assert(sizeof(dk_param_id) == 8, "dk_param_id");
_Static_assert(sizeof(dk_param_info_t) == 64, "dk_param_info_t");

#endif
