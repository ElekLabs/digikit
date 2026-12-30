/* mapping_ref: which mapping the user means: its slot and what the slot held then. A slot is used again after a delete, so the slot alone does not say which mapping it
 * is. The page takes it when its menu opens; a query of the Workbench gets it from the page. No firmware call. */
#ifndef MIDI_MAPPING_REF_H
#define MIDI_MAPPING_REF_H
#include <dk/platform/midi.h>

typedef struct mapping_ref {
    uint32_t slot;
    dk_midi_mapping mapping;
} mapping_ref;

/* 1 when the two records are equal. */
int mapping_same(const dk_midi_mapping *a, const dk_midi_mapping *b);
/* 1 when `row` is the mapping that `ref` means. */
int mapping_ref_is(const mapping_ref *ref, const dk_midi_row *row);

#endif
