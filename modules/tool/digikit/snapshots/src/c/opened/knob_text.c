/* knob_text: see knob_text.h. */
#include "knob_text.h"

#include <dk/core/text.h>

#include "../rules/rules.h"

/* The label of the parameter in capitals; 0 when it has none to give. */
static int name_of(const snapshots_calls *calls, dk_param_id id, char *out)
{
    dk_param_info_t info;
    if (calls->info(id, &info) != 0)
        return 0;
    uint32_t n = 0;
    /* a label of the full size has no NUL */
    for (; n < sizeof info.label && info.label[n]; n++) {
        const char c = info.label[n];
        out[n] = c >= 'a' && c <= 'z' ? (char)(c - 'a' + 'A') : c;
    }
    out[n] = 0;
    return 1;
}

/* A raw value is the knob's value times 256. */
static void value_of(int16_t raw, char *out)
{
    const int32_t steps = raw / 256;
    if (raw < 0 && steps) {
        out[0] = '-';
        dk_text_utoa(out + 1, (uint32_t)-steps);
    } else {
        dk_text_utoa(out, (uint32_t)(steps < 0 ? -steps : steps));
    }
}

void knob_text_of(const snapshots_calls *calls, const knob *one, knob_text *out)
{
    int32_t now;
    const rules_knob seen = rules_read(calls->get(one->id, one->track, &now));
    const int named = name_of(calls, one->id, out->name);
    if (!named)
        dk_text_copy(out->name, sizeof out->name, "UNKNOWN KNOB");
    value_of(one->target, out->value);
    out->state = seen == RULES_HERE      ? 0
                 : seen == RULES_UNKNOWN ? "CANNOT READ"
                 : named                 ? "OTHER MACHINE"
                                         : "MODULE NOT LOADED";
}
