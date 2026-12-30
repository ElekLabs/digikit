/**
 * @file dk/platform/menu_row.h
 *
 * A menu row opens the page of your module from the DIGIKIT menu.
 *
 * Declare one row in a constant with the name `dk_module_menu_row`:
 *
 *   static void open_page(void *arg);
 *
 *   const dk_menu_row_def dk_module_menu_row = { .size = sizeof(dk_menu_row_def), .open = open_page };
 *
 * The device shows the row while your module is loaded. The text of the row is the `name` of your module in `module.toml`.
 * The menu lists the rows of the modules by name.
 * `open` runs in the UI task when the user selects the row. It usually opens a view (<dk/platform/ui.h>). It must be short and must not wait.
 *
 * A module has one row. A module with no page declares none. */
#ifndef DK_PLATFORM_MENU_ROW_H
#define DK_PLATFORM_MENU_ROW_H
/* For maintainers: `patchkit pack` reads the constant from the built file (no code runs) and exports it; the runtime publishes the row with the module and withdraws it with it.
   Only a service file sets `text`, as it has no `[module] name` in its file. The layout is [limits.module_menu_row] of sdk/decl. */
#include <stddef.h>
#include <stdint.h>
#include <dk/shared/limits.h>

/** Runs when the user selects the row.
    @param arg the `arg` of the row */
typedef void dk_menu_row_open_fn(void *arg);

/** The menu row of a module. */
typedef struct dk_menu_row_def {
    uint32_t size;             /**< `sizeof(dk_menu_row_def)` */
    dk_menu_row_open_fn *open; /**< opens the page of the module */
    void *arg;                 /**< given to `open`, or NULL */
    const char *text; /**< NULL in a module. A service file gives 1 to 19 printable characters */
} dk_menu_row_def;

/* The layout of the struct is fixed: the module packer reads it. The check runs only on the device build. */
#if UINTPTR_MAX == 0xffffffffu
_Static_assert(sizeof(dk_menu_row_def) == DK_MENU_ROW_DEF_BYTES, "dk_menu_row_def size");
_Static_assert(offsetof(dk_menu_row_def, size) == 0, "dk_menu_row_def.size");
_Static_assert(offsetof(dk_menu_row_def, open) == DK_MENU_ROW_DEF_OPEN, "dk_menu_row_def.open");
_Static_assert(offsetof(dk_menu_row_def, arg) == DK_MENU_ROW_DEF_ARG, "dk_menu_row_def.arg");
_Static_assert(offsetof(dk_menu_row_def, text) == DK_MENU_ROW_DEF_TEXT, "dk_menu_row_def.text");
#endif

/** The name that a module with a menu row defines. */
extern const dk_menu_row_def dk_module_menu_row;
#endif
