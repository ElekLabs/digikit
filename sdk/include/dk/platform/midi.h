#ifndef DK_PLATFORM_MIDI_H
#define DK_PLATFORM_MIDI_H

/**
 * @file
 * The MIDI mappings of the `midi` service: a control change sets a knob, and a control change or a note runs an action of a module. The calls are `dk_midi_list`, `dk_midi_add`, `dk_midi_change`, `dk_midi_delete` and `dk_midi_revision`.
 * With LEARN the user makes a mapping on the panel: `dk_midi_learn_start`, `dk_midi_learn_action`, `dk_midi_learn_stop`, `dk_midi_learn_show` and `dk_midi_learn_state`. `dk_midi_names` gives the names of a knob of the firmware.
 */

#include <dk/platform/parameters.h>
#include <dk/shared/handles.h>
#include <dk/shared/limits.h>
#include <stdint.h>

/** The kind of a source: a control change. The numbers 98 to 101 choose an NRPN or an RPN and are no sources. The numbers 6, 38, 96 and 97 are the data of that
 * number, and sources while none is chosen on the channel. */
#define DK_MIDI_CC 1
/** The kind of a source: an NRPN. `number` is the NRPN number, MSB times 128 plus LSB. */
#define DK_MIDI_NRPN 2
/** The kind of a source: a note. Its target is an action. A note with a mapping does not sound. */
#define DK_MIDI_NOTE 3
/** The kind of a target: a knob of the firmware, named by `code`. */
#define DK_MIDI_STOCK 1
/** The kind of a target: a knob of a module, named by `param`. */
#define DK_MIDI_MODULE 2
/** The kind of a target: an action of a module, named by `param`. A note on, or a control change that goes to 64 or above, runs it (press and release). */
#define DK_MIDI_ACTION 3
/** `dk_midi_row::state`: a message of the source sets the knob now. */
#define DK_MIDI_WORKS 1
/** `dk_midi_row::state`: the knob is not there now. */
#define DK_MIDI_ABSENT 2
/** `dk_midi_row::state`: this version cannot use the mapping. You can delete it. */
#define DK_MIDI_UNKNOWN 3
/** `dk_midi_learn::stage`: LEARN is off. */
#define DK_MIDI_LEARN_OFF 0
/** `dk_midi_learn::stage`: LEARN waits for the press of a data knob. */
#define DK_MIDI_LEARN_KNOB 1
/** `dk_midi_learn::stage`: LEARN waits for a control of the MIDI controller. */
#define DK_MIDI_LEARN_CONTROL 2
/** The number of bytes of `dk_midi_action::module_name`, with its NUL. */
#define DK_MIDI_MODULE_BYTES 32
/** `dk_midi_learn::slot` when the last control did not save a mapping. */
#define DK_MIDI_NO_SLOT 0xffu

/** One mapping. */
struct dk_midi_mapping {
    uint16_t number;   /**< control change or note number, 0 to 127, or NRPN number */
    uint8_t source;    /**< the value of `dk_midi_source` */
    uint8_t target;    /**< the value of `dk_midi_target` */
    uint8_t from;      /**< the knob's value at CC value 0 */
    uint8_t to;        /**< the knob's value at CC value 127; it may be below `from` */
    uint16_t code;     /**< the firmware's code of a stock knob; 0 for a knob of a module */
    dk_param_id param; /**< the knob of a module; for a stock knob 0, or the value from the list */
};

/** One action of a loaded module, as `dk_midi_actions` gives it. */
typedef struct dk_midi_action {
    dk_param_id id;                    /**< what `dk_midi_mapping::param` of the action holds */
    char label[DK_ACTION_LABEL_BYTES]; /**< the label of the action, ended by NUL */
    char module_name
        [DK_MIDI_MODULE_BYTES]; /**< the name of the module, or its `<author>/<name>` id when its file has none, ended by NUL */
} dk_midi_action;

/** One used slot, as `dk_midi_list` gives it. */
struct dk_midi_row {
    dk_midi_mapping
        mapping; /**< the row is what you give `dk_midi_change` and `dk_midi_delete` to name this mapping */
    uint8_t slot;      /**< 0 to 63 */
    uint8_t state;     /**< DK_MIDI_WORKS, DK_MIDI_ABSENT or DK_MIDI_UNKNOWN */
    uint16_t reserved; /**< 0 */
};

/** The state of LEARN, as `dk_midi_learn_show` and `dk_midi_learn_state` give it. */
typedef struct dk_midi_learn {
    uint8_t stage;   /**< DK_MIDI_LEARN_OFF, DK_MIDI_LEARN_KNOB or DK_MIDI_LEARN_CONTROL */
    uint8_t slot;    /**< the slot of the last save, or DK_MIDI_NO_SLOT */
    uint16_t serial; /**< changes at each start, stop, press and control */
    /** 0, or why the last press or control was refused. A press: DK_E_STATE (no parameter page is open), DK_E_RANGE (the track cannot be set), DK_E_NOT_FOUND
     * (no parameter on this knob) or DK_E_UNMAPPABLE (the knob cannot be mapped). A control: an error of `dk_midi_add`. */
    int32_t reason;
    dk_midi_mapping
        mapping; /**< the selected knob, or the mapping of the last control. Its `source` is 0 when there is no knob. */
    uint32_t
        page; /**< while LEARN is on: a mark of the open parameter page, which changes with the page; 0 with no page open */
} dk_midi_learn;

/** The names of one knob of the firmware, as `dk_midi_names` gives them: the firmware's own texts, which stay in memory. Each ends with NUL. */
typedef struct dk_midi_knob_names {
    const char *name;       /**< the name of the knob */
    const char *owner;      /**< what the knob is part of */
    const char *short_name; /**< the short name of the knob */
} dk_midi_knob_names;

_Static_assert(sizeof(dk_midi_learn) == 28, "dk_midi_learn layout");
_Static_assert(sizeof(dk_midi_action) == 64, "dk_midi_action layout");
_Static_assert(sizeof(dk_midi_knob_names) == 3 * sizeof(char *), "dk_midi_knob_names layout");
_Static_assert(sizeof(dk_midi_mapping) == 16, "dk_midi_mapping layout");
_Static_assert(sizeof(dk_midi_row) == 20, "dk_midi_row layout");

/** Gives `dk_midi_mapping::source` for a source kind and a MIDI channel (0 to 15). */
static inline uint8_t dk_midi_source(uint32_t kind, uint32_t channel)
{
    return (uint8_t)(kind << 4 | (channel & 0xfu));
}

/** Gives `dk_midi_mapping::target` for a target kind and a track (from 0). */
static inline uint8_t dk_midi_target(uint32_t kind, uint32_t track)
{
    return (uint8_t)(kind << 5 | (track & 0x1fu));
}

/** Gives the kind of the source of `m`; 0 for none. */
static inline uint32_t dk_midi_source_kind(const dk_midi_mapping *m)
{
    return (uint32_t)m->source >> 4;
}

/** Gives the MIDI channel of `m`, 0 to 15. */
static inline uint32_t dk_midi_channel(const dk_midi_mapping *m)
{
    return m->source & 0xfu;
}

/** Gives the kind of the target of `m`. */
static inline uint32_t dk_midi_target_kind(const dk_midi_mapping *m)
{
    return (uint32_t)m->target >> 5;
}

/** Gives the track of `m`, from 0. */
static inline uint32_t dk_midi_track(const dk_midi_mapping *m)
{
    return m->target & 0x1fu;
}

#endif
