/**
 * @file dk/platform/project.h
 *
 * These structs describe the projects of the device: the list, the modules of a project and their saved settings.
 *
 * Use them in a module that shows projects. The calls are `dk_project_list`, `dk_project_get`, `dk_project_modules` and `dk_project_settings` (<dk/project/gen/imports.h>).
 * The calls only read, and they run in the UI task.
 *
 *   dk_project_entry e[16];
 *   int32_t n = dk_project_list(0, e, 16);     // for the next page, start at e[n - 1].slot + 1
 *
 *   dk_project_summary s;
 *   int32_t r = dk_project_get(slot, &s);      // 0, DK_E_AGAIN (call again in a later pass) or DK_E_NOT_FOUND
 *
 *   dk_project_setting v[4];
 *   uint32_t next;
 *   int32_t m = dk_project_settings(slot, id, id_len, s.counter, 0, v, 4, &next);
 *                                              // the number of entries, or an error; `next` is 0 after the last page
 *
 * DK_E_CHANGED means that the project was saved again. Read the summary again.
 *
 * Limits: a module that makes these calls needs the `project` service. */
#ifndef DK_PLATFORM_PROJECT_H
#define DK_PLATFORM_PROJECT_H

#include <dk/core/status.h>
#include <dk/shared/imports.h>
#include <stddef.h>
#include <stdint.h>

/* For maintainers: the layouts are explicit (padding is a field) and the service checks the same sizes. */

/** The bits of dk_project_entry.flags. */
#define DK_PROJECT_CURRENT 1u /**< the current project */
#define DK_PROJECT_DATA 2u    /**< the slot has a `.dkp` file in the store */
#define DK_PROJECT_DATA_UNKNOWN                                                                    \
    4u /**< DK_PROJECT_DATA is not known yet: the runtime has not finished the list of the files */

/** One project of the firmware's list. */
typedef struct dk_project_entry {
    uint8_t slot;     /**< 0 to 127 */
    uint8_t flags;    /**< DK_PROJECT_* bits */
    uint8_t name_len; /**< the number of bytes of the name */
    uint8_t name[16]; /**< as the firmware lists it, zero padded */
} dk_project_entry;
_Static_assert(sizeof(dk_project_entry) == 19, "dk_project_entry layout");
_Static_assert(offsetof(dk_project_entry, name) == 3, "dk_project_entry.name");

/** The values of dk_project_module.state. */
#define DK_PROJECT_MODULE_UNKNOWN                                                                  \
    0u /**< not loaded now; the calls do not say if the card has the module */
#define DK_PROJECT_MODULE_LOADED 1u /**< the module is loaded now */

/** The number of modules that a summary holds (`dk_project_modules` gives all of them), and the longest module id. */
#define DK_PROJECT_MODULES_MAX 8
#define DK_PROJECT_ID_MAX 31

/** One module of a project. */
typedef struct dk_project_module {
    uint8_t id_len;                /**< the number of bytes of the id */
    uint8_t id[DK_PROJECT_ID_MAX]; /**< `<author>/<name>`, without a NUL at the end */
    uint32_t hash;    /**< the file hash of the module at the last save of the project */
    uint8_t settings; /**< the number of saved settings of the module, at most 255 */
    uint8_t state;    /**< a DK_PROJECT_MODULE_* value */
    uint8_t pad[2];   /**< padding */
} dk_project_module;
_Static_assert(sizeof(dk_project_module) == 40, "dk_project_module layout");
_Static_assert(offsetof(dk_project_module, hash) == 32, "dk_project_module.hash");
_Static_assert(offsetof(dk_project_module, settings) == 36, "dk_project_module.settings");

/** The name, the save data and the modules of one project. */
typedef struct dk_project_summary {
    uint8_t slot;         /**< 0 to 127 */
    uint8_t name_len;     /**< the number of bytes of the name */
    uint8_t name[16];     /**< the name, padded with zeros */
    uint8_t pad[2];       /**< padding */
    uint32_t stamp;       /**< the save stamp of the firmware */
    uint32_t counter;     /**< the number of writes of the project file; 0 when there is no file */
    uint8_t module_count; /**< the number of filled entries in `modules` */
    uint8_t pad2;         /**< padding */
    uint16_t
        module_total; /**< the number of all modules of the project; `dk_project_modules` gives those after the first ones */
    dk_project_module modules[DK_PROJECT_MODULES_MAX]; /**< the first modules of the project */
} dk_project_summary;
_Static_assert(sizeof(dk_project_summary) == 32 + 40 * DK_PROJECT_MODULES_MAX,
               "dk_project_summary layout");
_Static_assert(offsetof(dk_project_summary, stamp) == 20, "dk_project_summary.stamp");
_Static_assert(offsetof(dk_project_summary, module_count) == 28, "dk_project_summary.module_count");
_Static_assert(offsetof(dk_project_summary, module_total) == 30, "dk_project_summary.module_total");
_Static_assert(offsetof(dk_project_summary, modules) == 32, "dk_project_summary.modules");

/** The number of value bytes that a dk_project_setting holds. */
#define DK_PROJECT_VALUE_HEAD 64

/** One saved setting of a module in a project. */
typedef struct dk_project_setting {
    uint8_t key_len;                     /**< the number of bytes of the key */
    uint8_t head_len;                    /**< the number of bytes in `head`, at most 64 */
    uint16_t value_len;                  /**< the length of the whole value */
    uint8_t key[47];                     /**< the key as the module wrote it */
    uint8_t head[DK_PROJECT_VALUE_HEAD]; /**< the first bytes of the value */
    uint8_t pad;                         /**< padding */
} dk_project_setting;
_Static_assert(sizeof(dk_project_setting) == 116, "dk_project_setting layout");
_Static_assert(offsetof(dk_project_setting, value_len) == 2, "dk_project_setting.value_len");
_Static_assert(offsetof(dk_project_setting, key) == 4, "dk_project_setting.key");
_Static_assert(offsetof(dk_project_setting, head) == 51, "dk_project_setting.head");

#endif
