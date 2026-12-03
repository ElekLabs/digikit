/* test/local-count-user: one local_count_item record for each of KEYS (the key is the body, one big-endian word), so the module claims that many units of the pool `counts` of the test
   service local-count. test/local-count-user-b includes this file with fewer keys (a second module identity: its keys differ). */
#include <dk/core/module.h>
#include "module_ids.h"

#ifndef KEYS
#define KEYS DK_KEY_A, DK_KEY_B, DK_KEY_C
#endif

static int32_t init(dk_module_ctx *ctx)
{
    static const uint32_t keys[] = {KEYS};
    uint32_t i;
    for (i = 0; i < sizeof keys / sizeof keys[0]; i++) {
        uint8_t body[DK_RECORD_A_LEN - 8];
        int32_t r;
        body[0] = (uint8_t)(keys[i] >> 24);
        body[1] = (uint8_t)(keys[i] >> 16);
        body[2] = (uint8_t)(keys[i] >> 8);
        body[3] = (uint8_t)keys[i];
        r = dk_record_add(ctx, DK_RECORD_A_SERVICE, DK_RECORD_A_KIND, body, sizeof body);
        if (r != DK_OK) {
            return r;
        }
    }
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
