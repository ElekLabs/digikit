/* calls: what the module asks of the runtime and of its services. A host test puts fakes here. All run in the UI task. */
#ifndef DK_SNAPSHOTS_CALLS_H
#define DK_SNAPSHOTS_CALLS_H
#include <dk/platform/parameters.h>
#include <stdint.h>

/* What `turn_goes_to_step` answers besides 0 (a turn of a knob goes into the sound). */
#define TURN_RECORDED 1  /* live recording writes it into steps */
#define TURN_TRIG_HELD 2 /* a TRIG is held: it goes into that step */

typedef struct snapshots_calls {
    int32_t (*get)(dk_param_id id, uint32_t track, int32_t *value);
    int32_t (*set)(dk_param_id id, uint32_t track, int32_t value);
    /* a number of the kit whose knobs `get` reads; 0 while there is none */
    uint32_t (*kit)(void);
    /* a number of the current project, its slot and name; 0 while there is none */
    uint32_t (*project)(void);
    /* a setting of the module: the length, or a negative status */
    int32_t (*load)(const char *key, void *out, uint32_t cap);
    /* a setting of the current project only */
    int32_t (*save)(const char *key, const void *value, uint32_t len);
    int32_t (*remove)(const char *key);
    /* the knobs, as `dk_param_next` and `dk_device_knobs_first` give them */
    int32_t (*next)(dk_param_id *p);
    int32_t (*device_first)(uint32_t track, dk_param_id *out);
    /* the labels and the scope of a parameter */
    int32_t (*info)(dk_param_id id, dk_param_info_t *out);
    void *(*alloc)(uint32_t bytes);
    void (*free)(void *block);
    int32_t (*selected_track)(void);
    /* a number of the sound of a track in the live kit: 0, DK_E_RANGE for a track with none to name, or a negative status */
    int32_t (*sound_mark)(uint32_t track, uint32_t *mark);
    /* the tracks of a kit whose sound was replaced as a whole and whose marks nobody has taken, and the take: 0, or a negative status */
    int32_t (*replaced)(uint32_t kit, uint32_t *tracks);
    int32_t (*replaced_take)(uint32_t kit, uint32_t tracks);
    /* 0, TURN_RECORDED, TURN_TRIG_HELD, or a negative status */
    int32_t (*turn_goes_to_step)(void);
    /* the pattern of the live kit, 0 to 127, or a negative status */
    int32_t (*pattern)(void);
} snapshots_calls;

#endif
