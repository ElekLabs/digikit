/* For a driver without the Rust crate: see fake-scripts.h. */
#include "fake-scripts.h"

int32_t script_vm_describe(const uint8_t *script, uint32_t len, script_vm_description *out)
{
    if (!len || script[0] >= fake_declaration_count)
        return -1;
    *out = *fake_declarations[script[0]];
    return 0;
}
