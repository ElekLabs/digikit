/* calls: what the module asks of the runtime and of its services. A host test puts fakes here. All run in the UI task. */
#ifndef DK_SNAPSHOTS_CALLS_H
#define DK_SNAPSHOTS_CALLS_H
#include <dk/platform/parameters.h>
#include <stdint.h>

typedef struct snapshots_calls {
    int32_t (*get)(dk_param_id id, uint32_t track, int32_t *value);
    int32_t (*set)(dk_param_id id, uint32_t track, int32_t value);
    /* a number of the kit whose knobs `get` reads; 0 while there is none */
    uint32_t (*kit)(void);
    /* a setting of the module: the length, or a negative status */
    int32_t (*load)(const char *key, void *out, uint32_t cap);
    /* a setting of the current project only */
    int32_t (*save)(const char *key, const void *value, uint32_t len);
    int32_t (*remove)(const char *key);
} snapshots_calls;

#endif
