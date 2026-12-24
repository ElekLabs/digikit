/* info_facts.h: what INFO says of a module. Hand-written. */
#ifndef INFO_FACTS_H
#define INFO_FACTS_H
#include <stdint.h>
#include "text_builder.h"

/* The facts of module i for its INFO page. The fit rule runs twice (the module alone, then next to the checked ones) and is run again
   for the checked set at the end, so the next fill of the list shows its verdicts. */
typedef struct info_facts {
    char author[DKRT_SCAN_AUTHOR + 1];
    txt size, dsp, cpu, needs, reason; /* empty: the menu does not have the fact */
    uint32_t version;
    uint8_t has_version;
    uint8_t fit;         /* the `fit` of dkm_info: 0 fits, 1 does not (reason), 2 not compatible */
    uint8_t fit_unknown; /* the `fit_unknown` of dkm_info */
    uint8_t traced;
    txt result;
} info_facts;

/* Gathers the facts of row i into f. */
void info_gather(int i, info_facts *f);

#endif
