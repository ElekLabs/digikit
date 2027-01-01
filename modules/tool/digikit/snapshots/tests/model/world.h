/* world: a fake device for the model test: two patterns with a kit each, two tracks, a project with its settings and a saved copy, and the faults that can be
   injected. It knows nothing of how the module works. A knob is an item on a track: the items 1 to 6 are the device's own and on every machine, each machine adds 20
   of module 1. A sound is what a mark tells: its machine and its name. */
#ifndef DK_SNAPSHOTS_MODEL_WORLD_H
#define DK_SNAPSHOTS_MODEL_WORLD_H
#include <stdint.h>

#include <dk/platform/parameters.h>

#define WORLD_KITS 2
#define WORLD_TRACKS 2
#define WORLD_COMMON 6
#define WORLD_OWN 20
#define WORLD_ITEMS (WORLD_COMMON + 2 * WORLD_OWN + 1) /* item 0 is none */
#define WORLD_KEYS 20
#ifndef WORLD_BYTES
#define WORLD_BYTES 1024
#endif

typedef struct world_setting {
    char key[12];
    uint8_t bytes[WORLD_BYTES];
    uint32_t len;
} world_setting;

/* What a project file holds. */
typedef struct world_project {
    int16_t value[WORLD_KITS][WORLD_TRACKS][WORLD_ITEMS];
    uint8_t machine[WORLD_KITS][WORLD_TRACKS];
    uint16_t name[WORLD_KITS][WORLD_TRACKS]; /* of the sound */
    world_setting settings[WORLD_KEYS];
    uint32_t number; /* which project this is */
} world_project;

typedef struct world {
    world_project live, saved;
    int kit;      /* the live pattern, and its kit */
    int queued;   /* the pattern that comes at the next pass, or -1 */
    int selected; /* track */
    int unloaded; /* the knobs of machine 1 are not there */
    int recording;
    int trig_held;
    int grid;         /* grid recording: a turn by hand with a TRIG held goes into the step */
    int fail_write;   /* the next write of a knob is refused */
    int failed_track; /* and the knob it hit, item 0 for none */
    uint32_t failed_item;
    int busy_store; /* loads of the settings answer busy */
    int bad_store;  /* loads of a way back give bytes that do not decode */
    int busy_knobs;
    int busy_place;  /* the save or removal of a snapshot answers busy */
    int fail_second; /* the second write of a setting answers busy, once */
    int writes;      /* of settings, while `fail_second` is set */
    int full;        /* saves that take more room are refused, for one operation */
    int packed;      /* the same while other data fills the project to its last byte */
    int no_memory;
    int blocks;
    uint32_t replaced
        [WORLD_KITS]; /* the service's marks: a bit for each track whose sound was written as a whole */
    /* every write of a knob goes to the oracle first */
    void (*on_set)(uint32_t item, uint32_t track, int32_t value);
} world;

extern world w;

dk_param_id world_id(uint32_t item);
/* Whether the knob is a choice. */
int world_choice(uint32_t item);
int world_has(int kit, uint32_t item, uint32_t track);
int32_t world_sound_mark(uint32_t track, uint32_t *mark);
int32_t world_get(dk_param_id id, uint32_t track, int32_t *value);
int32_t world_set(dk_param_id id, uint32_t track, int32_t value);
int32_t world_load(const char *key, void *out, uint32_t cap);
int32_t world_save(const char *key, const void *value, uint32_t len);
int32_t world_remove(const char *key);
int32_t world_next(dk_param_id *p);
int32_t world_device_first(uint32_t track, dk_param_id *out);
int32_t world_info(dk_param_id id, dk_param_info_t *out);
void *world_alloc(uint32_t bytes);
void world_free(void *block);
int32_t world_selected(void);
int32_t world_step(void);
int32_t world_pattern(void);
uint32_t world_kit(void);
uint32_t world_project_number(void);
int32_t world_replaced(uint32_t kit, uint32_t *tracks);
int32_t world_replaced_take(uint32_t kit, uint32_t tracks);

#endif
