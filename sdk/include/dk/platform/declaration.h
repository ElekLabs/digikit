/**
 * @file dk/platform/declaration.h
 *
 * A declaration says which machines, effects, parameters and custom pages your module has. It is constant data: no code runs.
 *
 * The packer checks the tables, and the device reads them when the module loads.
 *
 * There is one table for each kind of thing. A module has only the tables that it needs. Each table has a name and a count:
 *
 *   dk_module_machines,   dk_module_machines_count
 *   dk_module_effects,    dk_module_effects_count
 *   dk_module_parameters, dk_module_parameters_count
 *   dk_module_pages,      dk_module_pages_count
 *
 *   const dk_parameter_def dk_module_parameters[] = {
 *       { .size = sizeof(dk_parameter_def), .id = "decay", .unit = "pluck", .label = "Decay",
 *         .short_label = "DECAY", .max = 127 << 8, .def = 64 << 8 },
 *   };
 *   const uint32_t dk_module_parameters_count =
 *       sizeof dk_module_parameters / sizeof dk_module_parameters[0];
 *
 * Write the count with `sizeof`, as shown. Set each field that you do not use to 0.
 *
 * The order of the parameters of a machine or an effect is the order of its DSP words.
 *
 * The firmware smooths a new value of a number over about 150 ms. A choice of a machine goes to your voice at once: a parameter with `offered`, with the row
 * DK_ROW_ONOFF, DK_ROW_PLAY or DK_ROW_SLOT, or with a glyph that has one picture for each state. You do not set a flag for this.
 * Modes that you declare as a plain number (0 to 3, for example) are a number, and the sound glides between them. The packer warns about a number of a machine with 16
 * values or fewer: declare the modes with `offered`.
 *
 * An id is 1 to 31 characters: lower-case letters, digits, "-" and "_". A saved project names your machine, effect or parameter by its id. Thus you cannot remove, rename or reorder an id. You can add an id after the others.
 *
 * Each parameter in your module has its own id, in all your machines and effects. Settings are included. The label can be the same: two machines can each show "Decay", with the ids
 * "kick-decay" and "snare-decay". The packer refuses a module that uses a parameter id two times.
 * Your module keeps the list of its ids in the file `declared_ids.txt`, beside `module.toml`. Commit this file with your source. To write it, run
 * `mise run module:pack -- <author/name> --device dt2 --write-ids`. It has one id on each line, in table order:
 *
 *   machine pluck
 *   parameter pluck decay
 *
 * A setting of the module is a parameter without a unit: its line is `parameter - <id>`.
 *
 * A setting that names its word in `arg` (a `static volatile int32_t` of yours) is a parameter that every caller of <dk/platform/parameters.h> can read and set: the
 * value is on no track, and you read the word to see a new value. It needs runtime 0.21.11. */
#ifndef DK_PLATFORM_DECLARATION_H
#define DK_PLATFORM_DECLARATION_H
/* For maintainers: `patchkit pack` reads the tables from the built module and lists each table and its count as exports. `packages/module-tables` reads them by the offsets of
   `[limits.module_declaration]` of sdk/decl and holds the rules. */
#include <stddef.h>
#include <stdint.h>
#include <dk/page/gen/page_consts.h>
#include <dk/page/page.h>
#include <dk/shared/handles.h>
#include <dk/shared/limits.h>

/** `flags` of an effect: `mix_def` is the default of the MIX knob. */
#define DK_EFFECT_MIX_SET DK_EFFECT_FLAG_MIX_SET
/** `flags` of a parameter of a machine: a note keeps the value that the parameter had at its start. */
#define DK_PARAM_LATCHED DK_PARAMETER_FLAG_LATCHED
/** `flags` of a parameter: an LFO cannot move it. */
#define DK_PARAM_NO_LFO DK_PARAMETER_FLAG_NO_LFO
/**
 * `flags` of a parameter of an effect: the knob has steps (a switch or a list). The effect gets each
 * value at once. The value of a knob without this flag glides to its new position.
 */
#define DK_PARAM_STEPPED DK_PARAMETER_FLAG_STEPPED
/** `flags` of a parameter of a machine: it never takes the knob that is the track's level. Parameters take the knob places of a device in the order of the table, then the
 * places with no knob; this one passes the level's knob by. Its place follows from the parameters before it: declare a new parameter last. Do not change the flag of a
 * parameter that has saved values. */
#define DK_PARAM_KEEPS_LEVEL DK_PARAMETER_FLAG_KEEPS_LEVEL

/**
 * `offered` of a list parameter of a machine: the options the knob offers, in knob order, 1 to 8 values from 0 to 7 (units). The knob steps through this list, so
 * the stored values need not be in order. Use it with `retired`. All loaded modules together have at most `DK_LIST_PARAMS` list parameters.
 */
#define DK_OFFERED(...) DK_OFFERED_(__VA_ARGS__, -1, -1, -1, -1, -1, -1, -1, -1)
#define DK_OFFERED_(a, b, c, d, e, f, g, h, ...)                                                   \
    (DK_NIBBLE_(a, 0) | DK_NIBBLE_(b, 1) | DK_NIBBLE_(c, 2) | DK_NIBBLE_(d, 3) |                   \
     DK_NIBBLE_(e, 4) | DK_NIBBLE_(f, 5) | DK_NIBBLE_(g, 6) | DK_NIBBLE_(h, 7))
#define DK_NIBBLE_(value, at) ((uint32_t)((value) + 1) << (4 * (at)))
/**
 * `retired` of a list parameter: the option `value` is no longer offered, and `successor`, an offered option, is its successor. A value saved with a retired option
 * plays as before and is shown under its name, and the knob goes on from the place of its successor. Parameters that depend on the list (`depends`) count only while
 * it holds an option that is not retired. Join several with `|`.
 */
#define DK_RETIRED(value, successor) DK_NIBBLE_(successor, value)

/** One machine of a module. */
typedef struct dk_machine_def {
    uint32_t size;           /**< `sizeof(dk_machine_def)` */
    const char *id;          /**< the id */
    const char *label;       /**< the long name, 1 to 23 characters */
    const char *short_label; /**< the short name, 1 to 23 characters */
} dk_machine_def;

/** One effect of a module. */
typedef struct dk_effect_def {
    uint32_t size;           /**< `sizeof(dk_effect_def)` */
    const char *id;          /**< the id */
    const char *label;       /**< the long name, 1 to 23 characters */
    const char *short_label; /**< the short name, 1 to 3 characters */
    uint32_t routes;         /**< where it can run, DK_ROUTE_*; 0 is the master only */
    uint32_t route_def;      /**< where it runs first, one of `routes`; 0 is the master */
    uint32_t mix_def;        /**< the default of the MIX knob, 0 to 127, with DK_EFFECT_MIX_SET */
    uint32_t flags;          /**< DK_EFFECT_MIX_SET, or 0 */
} dk_effect_def;

/**
 * One parameter: a knob of a machine or an effect, or a setting of the module.
 *
 * A value of a machine is in knob steps times 256. An effect parameter gives the decimal range that
 * its DSP code reads in place of `min`, `max` and `def`.
 */
typedef struct dk_parameter_def {
    uint32_t size;     /**< `sizeof(dk_parameter_def)` */
    const char *id;    /**< the id, different for each parameter of the module */
    const char *unit;  /**< the id of the machine or effect, or NULL for a setting */
    const char *label; /**< the name: 1 to 31 characters, 1 to 23 for an effect */
    const char
        *short_label;      /**< the name under the knob: 1 to 15 characters, 1 to 6 for an effect */
    const dk_glyph *glyph; /**< a glyph in place of the knob, or NULL */
    int32_t min;           /**< machine and setting: the lowest value */
    int32_t max;           /**< machine and setting: the highest value */
    int32_t def;           /**< machine and setting: the default */
    uint16_t feel;         /**< machine: how the knob behaves, DK_ROW_* */
    uint8_t role;          /**< machine: DK_ROLE_NONE or DK_ROLE_TUNE */
    uint8_t display;       /**< effect: DK_PERCENT or DK_BIPOLAR */
    uint16_t
        flags;     /**< DK_PARAM_LATCHED, DK_PARAM_NO_LFO, DK_PARAM_STEPPED, DK_PARAM_KEEPS_LEVEL */
    uint8_t scope; /**< setting only: DK_SCOPE_TRACK or DK_SCOPE_KIT */
    uint8_t reserved; /**< 0 */
    float dsp_min;    /**< effect: the value at the lowest knob position */
    float dsp_max;    /**< effect: the value at the highest knob position */
    float dsp_def;    /**< effect: the default */
    const char
        *above; /**< machine: the id of an earlier parameter that this one stays above, or NULL */
    uint32_t min_gap; /**< the smallest distance to `above`, in raw units, 1 to 255 */
    dk_param_click_fn
        *on_click; /**< machine: runs at a click of the knob with its value, or NULL */
    void *arg;     /**< given to `on_click`; of a setting, the word that holds its value, or NULL */
    const char *
        depends; /**< machine: the id of an earlier list parameter with retired options, or NULL. While the list holds one, the first turn of this parameter first
                       gives the list its successor and each dependent its default, in the sound, and then turns as always */
    uint32_t offered; /**< machine: the options of a list parameter, `DK_OFFERED`, or 0 */
    uint32_t retired; /**< machine: the retired options of a list parameter, `DK_RETIRED`, or 0 */
} dk_parameter_def;

/** What one encoder of a custom page holds. A page holds at least one. */
typedef struct dk_page_bind {
    uint8_t kind;  /**< DK_BIND_NONE, DK_BIND_PARAM or DK_BIND_LOCAL */
    uint8_t index; /**< the position in `dk_module_parameters`, or the number of your own control */
    uint8_t reserved[2]; /**< 0 */
} dk_page_bind;

/** One page of a machine.
 *
 *  A custom page has a `draw` and an `input`. The knob page is made from the parameters of the machine and needs no entry: its title and tab are the labels of the machine.
 *  An entry with no `draw` and no `input` gives the knob page other texts. Such an entry sets only `size`, `unit`, `label` and `short_label`. A machine has one at most, and it
 *  must have a parameter. */
typedef struct dk_page_def {
    uint32_t size;           /**< `sizeof(dk_page_def)` */
    const char *unit;        /**< the id of the machine */
    const char *label;       /**< the title, 1 to 23 characters */
    const char *short_label; /**< the label of the tab, 1 to 23 characters */
    uint32_t flags;          /**< DK_PAGE_* (<dk/page/page.h>) */
    dk_page_draw_fn
        *draw; /**< draws the page; NULL, with `input`, for the texts of the knob page */
    dk_page_input_fn
        *input; /**< gets the turns of your own controls; NULL only when `draw` is NULL */
    void *arg;  /**< given to `draw` and `input` */
    dk_page_bind binds[DK_PAGE_BINDS]; /**< one for each encoder */
} dk_page_def;

/* The layouts are fixed: the module packer and the loader read the tables, each entry by its own `size`. A later field goes at the end and 0 in it means "as before";
   its size goes into packages/module-tables/src/record_sizes.rs, or the build fails. The checks run only on the device build. */
_Static_assert(DK_PAGE_STOCK_OVERLAY == DK_PAGE_FLAG_STOCK_OVERLAY, "DK_PAGE_STOCK_OVERLAY");
_Static_assert(DK_PAGE_WIDE_CANVAS == DK_PAGE_FLAG_WIDE_CANVAS, "DK_PAGE_WIDE_CANVAS");
#if UINTPTR_MAX == 0xffffffffu
#define DK_AT(type, field, at) _Static_assert(offsetof(type, field) == (at), #type "." #field)
_Static_assert(sizeof(dk_machine_def) == DK_MACHINE_DEF_BYTES, "dk_machine_def size");
DK_AT(dk_machine_def, id, DK_IDENTITY_DEF_ID);
DK_AT(dk_machine_def, label, DK_IDENTITY_DEF_LABEL);
DK_AT(dk_machine_def, short_label, DK_IDENTITY_DEF_SHORT_LABEL);
_Static_assert(sizeof(dk_effect_def) == DK_EFFECT_DEF_BYTES, "dk_effect_def size");
DK_AT(dk_effect_def, id, DK_IDENTITY_DEF_ID);
DK_AT(dk_effect_def, label, DK_IDENTITY_DEF_LABEL);
DK_AT(dk_effect_def, short_label, DK_IDENTITY_DEF_SHORT_LABEL);
DK_AT(dk_effect_def, routes, DK_EFFECT_DEF_ROUTES);
DK_AT(dk_effect_def, route_def, DK_EFFECT_DEF_ROUTE_DEF);
DK_AT(dk_effect_def, mix_def, DK_EFFECT_DEF_MIX_DEF);
DK_AT(dk_effect_def, flags, DK_EFFECT_DEF_FLAGS);
_Static_assert(sizeof(dk_parameter_def) == DK_PARAMETER_DEF_BYTES, "dk_parameter_def size");
DK_AT(dk_parameter_def, id, DK_PARAMETER_DEF_ID);
DK_AT(dk_parameter_def, unit, DK_PARAMETER_DEF_UNIT);
DK_AT(dk_parameter_def, label, DK_PARAMETER_DEF_LABEL);
DK_AT(dk_parameter_def, short_label, DK_PARAMETER_DEF_SHORT_LABEL);
DK_AT(dk_parameter_def, glyph, DK_PARAMETER_DEF_GLYPH);
DK_AT(dk_parameter_def, min, DK_PARAMETER_DEF_MIN);
DK_AT(dk_parameter_def, max, DK_PARAMETER_DEF_MAX);
DK_AT(dk_parameter_def, def, DK_PARAMETER_DEF_DEF);
DK_AT(dk_parameter_def, feel, DK_PARAMETER_DEF_FEEL);
DK_AT(dk_parameter_def, flags, DK_PARAMETER_DEF_FLAGS);
DK_AT(dk_parameter_def, dsp_min, DK_PARAMETER_DEF_DSP_MIN);
DK_AT(dk_parameter_def, dsp_max, DK_PARAMETER_DEF_DSP_MAX);
DK_AT(dk_parameter_def, dsp_def, DK_PARAMETER_DEF_DSP_DEF);
DK_AT(dk_parameter_def, above, DK_PARAMETER_DEF_ABOVE);
DK_AT(dk_parameter_def, min_gap, DK_PARAMETER_DEF_MIN_GAP);
DK_AT(dk_parameter_def, on_click, DK_PARAMETER_DEF_ON_CLICK);
DK_AT(dk_parameter_def, arg, DK_PARAMETER_DEF_ARG);
DK_AT(dk_parameter_def, depends, DK_PARAMETER_DEF_DEPENDS);
DK_AT(dk_parameter_def, offered, DK_PARAMETER_DEF_OFFERED);
DK_AT(dk_parameter_def, retired, DK_PARAMETER_DEF_RETIRED);
_Static_assert(sizeof(dk_page_def) == DK_PAGE_DEF_BYTES, "dk_page_def size");
DK_AT(dk_page_def, unit, DK_PAGE_DEF_UNIT);
DK_AT(dk_page_def, label, DK_PAGE_DEF_LABEL);
DK_AT(dk_page_def, short_label, DK_PAGE_DEF_SHORT_LABEL);
DK_AT(dk_page_def, flags, DK_PAGE_DEF_FLAGS);
DK_AT(dk_page_def, draw, DK_PAGE_DEF_DRAW);
DK_AT(dk_page_def, input, DK_PAGE_DEF_INPUT);
DK_AT(dk_page_def, arg, DK_PAGE_DEF_ARG);
DK_AT(dk_page_def, binds, DK_PAGE_DEF_BINDS);
#undef DK_AT
#endif

/** The names that a module with a declaration defines. */
extern const dk_machine_def dk_module_machines[];
extern const uint32_t dk_module_machines_count;
extern const dk_effect_def dk_module_effects[];
extern const uint32_t dk_module_effects_count;
extern const dk_parameter_def dk_module_parameters[];
extern const uint32_t dk_module_parameters_count;
extern const dk_page_def dk_module_pages[];
extern const uint32_t dk_module_pages_count;

#endif /* DK_PLATFORM_DECLARATION_H */
