/**
 * @file dk/core/module.h
 *
 * The module definition is the entry point of a module: the constant `dk_module` with the functions that the runtime calls.
 *
 * Every module defines it one time: `const dk_module_def dk_module = {.init = init};`. The build finds it by its name. Each field can be NULL.
 * The runtime gives your functions a `dk_module_ctx`. You pass it back to the `_open` calls of the services.
 *
 * Open your services in `init` (`dk_*_open`).
 * A service that another module provides (screen, input, USB, DSP link) can be absent: its `_open` then returns `DK_E_MISSING`. Your module decides if it can run without it.
 */
#ifndef DK_MODULE_H
#define DK_MODULE_H
/* For maintainers: see docs/plans/sdk.md section 5. `patchkit pack` finds `dk_module` by its symbol and writes `init`, `fini`, `tick` and `menu` into the .dkm header. The imports are
   generated from sdk/sdk.toml. The services are core/ui, core/input, core/usb-bulk and core/dsp-link. A parameter that takes the module context is named `ctx`, a user-data pointer `arg`. */

#include <stdint.h>
#include <dk/core/status.h>
#include <dk/shared/imports.h>

#ifndef DK_OK
#define DK_OK 0 /**< success; a failure is a negative `DK_E_*` code (<dk/core/status.h>) */
#endif

/** Removed. Declare machines with tables (<dk/platform/declaration.h>). The name stays only to stop the build of an old source with that answer. */
void dk_machine_add()
    __attribute__((unavailable("declare machines with tables: docs/MODULE-AUTHORING.md 5.2")));
/** Removed. Declare effects with tables (<dk/platform/declaration.h>). The name stays only to stop the build of an old source with that answer. */
void dk_fx_add()
    __attribute__((unavailable("declare effects with tables: docs/MODULE-AUTHORING.md 5.4")));

/** The functions of a module. Each one can be NULL. All run in the UI task. */
typedef struct dk_module_def {
    /** Runs one time after the module loads. Declare your content and open your services. Return `DK_OK`; any other result unloads the module. */
    int32_t (*init)(dk_module_ctx *ctx);
    /** Runs when the module unloads. It does not run when `init` fails or the load is refused. */
    void (*fini)(dk_module_ctx *ctx);
    /** Runs in each pass of the UI task after `init` succeeded. Keep it short and do not wait. */
    void (*tick)(dk_module_ctx *ctx);
    /** Runs when the user opens the SETTINGS... page of the module in DIGIKIT > MODULES. Add your rows to `menu`. It needs the screen service (core/ui). */
    void (*menu)(dk_module_ctx *ctx, dk_ui_menu *menu);
} dk_module_def;

/** The constant that each module defines. */
extern const dk_module_def dk_module;

#endif
