#ifndef DK_PLATFORM_MIDI_H
#define DK_PLATFORM_MIDI_H

/**
 * @file
 * The MIDI mappings of the `midi` service: a control change sets a knob. The calls are `dk_midi_list`, `dk_midi_save`, `dk_midi_delete` and `dk_midi_revision`.
 */

#include <dk/platform/parameters.h>
#include <stdint.h>

/** The kind of a source: a control change. The values 2 (NRPN) and 3 (note) are reserved. */
#define DK_MIDI_CC 1
/** The kind of a target: a knob of the firmware, named by `code`. */
#define DK_MIDI_STOCK 1
/** The kind of a target: a knob of a module, named by `param`. The value 3 (action) is reserved. */
#define DK_MIDI_MODULE 2
/** `dk_midi_row::state`: a message of the source sets the knob now. */
#define DK_MIDI_WORKS 1
/** `dk_midi_row::state`: the knob is not there now. */
#define DK_MIDI_ABSENT 2
/** `dk_midi_row::state`: this version cannot use the mapping. You can delete it. */
#define DK_MIDI_UNKNOWN 3
/** The slot of `dk_midi_save` for no specified slot. */
#define DK_MIDI_ANY 0xffffffffu

/** One mapping. */
typedef struct dk_midi_mapping {
    uint16_t number;   /**< control change number, 0 to 127 */
    uint8_t source;    /**< the value of `dk_midi_source` */
    uint8_t target;    /**< the value of `dk_midi_target` */
    uint8_t from;      /**< the knob's value at CC value 0 */
    uint8_t to;        /**< the knob's value at CC value 127; it may be below `from` */
    uint16_t code;     /**< the firmware's code of a stock knob; 0 for a knob of a module */
    dk_param_id param; /**< the knob of a module; for a stock knob 0, or the value from the list */
} dk_midi_mapping;

/** One used slot, as `dk_midi_list` gives it. */
typedef struct dk_midi_row {
    dk_midi_mapping mapping; /**< you can give it to `dk_midi_save` */
    uint8_t slot;            /**< 0 to 63 */
    uint8_t state;           /**< DK_MIDI_WORKS, DK_MIDI_ABSENT or DK_MIDI_UNKNOWN */
    uint16_t reserved;       /**< 0 */
} dk_midi_row;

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
