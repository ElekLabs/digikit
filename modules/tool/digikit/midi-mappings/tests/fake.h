/* What the host drivers and the stories put in place of the device: the midi service and the parameters over made-up mappings (fake_service.c). */
#ifndef MIDI_MAPPINGS_FAKE_H
#define MIDI_MAPPINGS_FAKE_H
#include <dk/platform/midi.h>

#include "../src/c/mapping_page.h"

typedef struct midi_fake_service {
    dk_midi_row row[MAPPING_SLOTS]; /* by slot; a slot with `used` 0 is empty */
    uint8_t used[MAPPING_SLOTS];
    uint32_t revision, blocks;
    int loaded;     /* the module of the module knobs is loaded */
    int32_t refuse; /* the status that a list, a save, a delete and a start of LEARN give, or 0 */
    dk_midi_learn learn;
    dk_midi_action action[ACTION_SLOTS]; /* the actions of the loaded modules */
    uint32_t actions;
    dk_param_id learned; /* the action of the last LEARN ACTION */
    /* what was asked */
    int lists, deletes, saves, starts, stops;
    dk_midi_mapping saved; /* the mapping of the last save */
    dk_midi_row seen;      /* the row that the last save or delete named */
} midi_fake_service;

/* The tracks with a sound of the fake device; the same number is its FX track. */
#define MIDI_FAKE_TRACKS 16u

extern midi_fake_service midi_fake;
extern const mapping_page_effects midi_fake_effects;

/* A change behind the caller's back: the mapping in `slot` goes. */
void midi_fake_remove(uint32_t slot);
/* A service with no mapping. */
void midi_fake_empty(void);
/* A knob of the firmware, by its number in the fake's table of names (0 to FAKE_STOCK_KNOBS - 1). */
enum {
    FAKE_CUTOFF,
    FAKE_DECAY,
    FAKE_LONG,
    FAKE_START,
    FAKE_PAN,
    FAKE_ENV,
    FAKE_TIME,
    FAKE_STOCK_KNOBS
};
void midi_fake_stock(uint32_t slot, uint32_t knob, uint32_t cc, uint32_t channel, uint32_t track);
/* A knob of a module, which has its name while `midi_fake.loaded`. */
void midi_fake_module_knob(uint32_t slot, uint32_t cc, uint32_t track);
/* A record that this version cannot use. */
void midi_fake_unusable(uint32_t slot);
/* An action of a module, after those there are. */
void midi_fake_action(uint32_t module, const char *module_name, uint32_t action, const char *label);
/* A mapping of the note or control `number` to the action. */
void midi_fake_action_mapping(uint32_t slot, uint32_t kind, uint32_t number, uint32_t module,
                              uint32_t action);
/* Two modules with three actions, the first of them mapped to a note. */
void midi_fake_sample_actions(void);
/* Two tracks and FX: what most pictures and tests show. */
void midi_fake_sample(void);

#endif
