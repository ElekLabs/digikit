/* Made-up scripts for a driver without the Rust crate. The first byte of a fake file is the
 * place of its declaration in `fake_declarations`, which fake-describe.c reads. */
#ifndef FAKE_SCRIPTS_H
#define FAKE_SCRIPTS_H
#include "generator/script_vm.h"
#include "generator/shipped_scripts.h"

extern const script_vm_description *const fake_declarations[];
extern const uint32_t fake_declaration_count;

#endif
