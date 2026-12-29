#ifndef DK_PLATFORM_MIDI_H
#define DK_PLATFORM_MIDI_H

/**
 * @file
 * The MIDI mappings of the `midi` service: a control change sets a knob. The calls are `dk_midi_list`, `dk_midi_save`, `dk_midi_delete` and `dk_midi_revision`.
 */

#include <dk/platform/parameters.h>
#include <stdint.h>

/** `dk_midi_mapping::target` of an empty slot. */
#define DK_MIDI_EMPTY 0
/** `dk_midi_mapping::target`: a knob of the firmware, named by `code`. */
#define DK_MIDI_STOCK 1
/** `dk_midi_mapping::target`: a knob of a module, named by `param`. */
#define DK_MIDI_MODULE 2
/** `dk_midi_list` sets this bit in `target` when the knob of the mapping is there now. */
#define DK_MIDI_LIVE 0x80

/** One mapping. */
typedef struct dk_midi_mapping {
    uint8_t channel; /**< MIDI channel, 0 to 15 */
    uint8_t cc;      /**< control change number, 0 to 127 */
    uint8_t track;   /**< track, from 0 */
    uint8_t target;  /**< DK_MIDI_STOCK or DK_MIDI_MODULE */
    uint8_t from;    /**< the knob's value at CC value 0 */
    uint8_t to;      /**< the knob's value at CC value 127; it may be below `from` */
    uint16_t code;   /**< the firmware's code of a stock knob; 0 for a knob of a module */
    dk_param_id
        param; /**< the knob of a module; the service keeps its own data here for a stock knob */
} dk_midi_mapping;

_Static_assert(sizeof(dk_midi_mapping) == 16, "dk_midi_mapping layout");

#endif
