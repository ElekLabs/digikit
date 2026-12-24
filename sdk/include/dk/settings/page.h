/**
 * @file dk/settings/page.h
 *
 * A settings page is a page of saved settings that you describe with a table of fields.
 *
 * Use it for the settings of your module in DIGIKIT > MODULES > your module > SETTINGS.... You give the fields, your settings handle and your screen handle.
 * Call `dk_settings_page_init` in `init`, and `dk_settings_page_fill` in the `menu` function of your module. All calls run in the UI task.
 *
 * A field is a switch (BOOL), a number (INT) or a list of options (ENUM). The page saves a field after each change, then calls your `changed` function.
 * When the save fails, the old value comes back and the page shows NOT SAVED.
 * Each value is stored as decimal text under the key of its field. A missing or bad value reads as the default.
 * The stored number of an option is its position, so add new options only at the end.
 *
 * The page is source code in the SDK: the module build links it into your module.
 * Limits: a module has one page, with at most 12 fields.
 */
#ifndef DK_SETTINGS_PAGE_H
#define DK_SETTINGS_PAGE_H
/* For maintainers: the code is sdk/src/settings/field.c and page.c, on <dk/platform/settings.h> and <dk/platform/ui.h>, with no import of its own (docs/design/ui-rules.md, RC3m). The page fills
   the menu that `dk_module.menu` gets, so the module builds no menu of its own and stays unloadable and reloadable. A change from outside arrives through the module's reload. */
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/core/status.h>
#include <dk/platform/settings.h>
#include <dk/platform/ui.h>

enum { DK_SETTINGS_BOOL, DK_SETTINGS_INT, DK_SETTINGS_ENUM };
enum { DK_SETTINGS_RESTART = 1 }; /**< a flag: the value applies at the next restart */

#define DK_SETTINGS_FIELDS 12 /**< fields per page, at most */
#define DK_SETTINGS_KEY 31    /**< characters of a key, at most */

/** One field of a settings page. */
typedef struct dk_settings_field {
    const char *
        key; /**< the key: 1 to 31 printable ASCII characters, no space, "/" or ".."; one for each field. The module name, "/" and the key have at most 47 characters; `dk_settings_page_init` does not check this. */
    const char *label; /**< the text of the row, in capitals */
    uint8_t kind;      /**< `DK_SETTINGS_BOOL`, `DK_SETTINGS_INT` or `DK_SETTINGS_ENUM` */
    uint8_t
        flags; /**< 0, or `DK_SETTINGS_RESTART`: the page then shows ON NEXT RESTART after a change */
    int16_t def; /**< the default; 0 or 1 for a BOOL */
    int16_t min; /**< INT: the lowest value, -99 or more. ENUM: 0. BOOL: not used */
    int16_t
        max; /**< INT: the highest value, 999 or less. ENUM: the last option, 1 to 31. BOOL: not used */
    const char *const *
        labels; /**< ENUM: `max + 1` option texts; else NULL. "LABEL OPTION" must fit in 23 characters */
} dk_settings_field;

/** Runs after the page saved a change by the user. `field` is the position in your table. For an ENUM, `value` is the option. */
typedef void dk_settings_changed_fn(void *arg, uint32_t field, int32_t value);

/** The description of a settings page. The page copies this struct, but keeps `fields`: put the table in static memory. */
typedef struct dk_settings_page_desc {
    const dk_settings_field *fields; /**< your fields; static memory */
    uint32_t count;                  /**< the number of fields, 1 to `DK_SETTINGS_FIELDS` */
    dk_settings_changed_fn *changed; /**< can be NULL */
    void *arg;                       /**< given to `changed` */
} dk_settings_page_desc;

/**
 * Checks the table and loads all values. Call it in `init`. A label (and "LABEL OPTION") must fit in 23 characters.
 * @param desc the page description
 * @param settings your settings, from `dk_settings_open`
 * @param ui your screen handle, from `dk_ui_open`; NULL is allowed when no field is an ENUM
 * @return `DK_OK`, or an error. `DK_E_MISSING`: an argument is missing. `DK_E_FORMAT`: a bad key, kind, range, label or count, or a key used two times.
 * `DK_E_EXISTS`: the page is set up already, and nothing changes.
 */
int32_t dk_settings_page_init(const dk_settings_page_desc *desc, dk_settings *settings, dk_ui *ui);
/** Adds the rows of the page to the menu. Call it from the `menu` function of your module. Without a set up page, it adds the row NO SETTINGS. */
void dk_settings_page_fill(dk_ui_menu *menu);
/** Returns the value of a field. Returns 0 for a field that does not exist, or before `dk_settings_page_init`. */
int32_t dk_settings_page_value(uint32_t field);
/**
 * Sets a field from your code and saves it. The value is limited to the range of the field, and an open page shows it. `changed` does not run.
 * Call it from the UI task.
 * @return `DK_OK`; `DK_E_NOT_FOUND` for a field that does not exist; or the error of the save, with the old value kept
 */
int32_t dk_settings_page_set(uint32_t field, int32_t value);
#endif
