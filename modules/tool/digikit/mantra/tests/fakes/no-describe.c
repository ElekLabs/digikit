/* For a driver without the Rust crate: it reads no script. */
#include "generator/script_vm.h"

int32_t script_vm_describe(const uint8_t *script, uint32_t len, script_vm_description *out)
{
    (void)script;
    (void)len;
    (void)out;
    return -1;
}
