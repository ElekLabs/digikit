/* Experimental tool view revision 1. DT2 adapter initially.
 * One boot-resident client. Register in init, create/show in the UI task.
 * Descriptor, callbacks and arg live until module unload. The resident adapter
 * withdraws the descriptor and invalidates outstanding name callbacks on unload.
 * Register as the last successful init action of a CF-only consumer. Failed
 * init / later DSP-load rollback is not a supported callback lifetime.
 * Native view objects/encoders/name windows stay behind this boundary.
 * Draw callbacks may use the canvas only during that call. Coordinates are
 * native screen coordinates, clipped by the adapter; text y is its baseline.
 * Input callbacks must be short and return 1 only when consuming the event.
 * BACKGROUND observes keys before normal dispatch, including while another
 * screen is open. MAIN and FOCUSED deliver normal key handling. ABANDONED is
 * an undelivered release: clear a held gesture, never perform an action.
 * No callback or SDK call waits for recording, storage or reader completion.
 */
#ifndef DK_TOOL_VIEW_H
#define DK_TOOL_VIEW_H
#include <dk/core/module.h>

#define DK_TOOL_VIEW_REVISION 1u
enum dk_tool_event_kind { DK_TOOL_KEY = 1, DK_TOOL_ENCODER = 2 };
enum dk_tool_event_scope { DK_TOOL_BACKGROUND, DK_TOOL_MAIN, DK_TOOL_FOCUSED, DK_TOOL_ABANDONED };
enum dk_tool_key_flags { DK_TOOL_DOWN = 1, DK_TOOL_REPEAT = 2, DK_TOOL_HOLD = 4 };
#define DK_TOOL_FUNC 1u
/* Logical key identities. Adapters translate device events to these values. */
enum dk_tool_key {
    DK_TOOL_TRIG_PAGE = 1,
    DK_TOOL_SRC = 2,
    DK_TOOL_FLTR = 3,
    DK_TOOL_AMP = 4,
    DK_TOOL_FX = 5,
    DK_TOOL_MOD = 6,
    DK_TOOL_LFO = 7,
    DK_TOOL_YES = 10,
    DK_TOOL_UP = 11,
    DK_TOOL_NO = 12,
    DK_TOOL_LEFT = 13,
    DK_TOOL_DOWN_KEY = 14,
    DK_TOOL_RIGHT = 15,
    DK_TOOL_TRACK = 16,
    DK_TOOL_FUNCTION = 17,
    DK_TOOL_RECORD = 19,
    DK_TOOL_PLAY = 20,
    DK_TOOL_STOP = 21,
    DK_TOOL_SONG = 24,
    DK_TOOL_TRIG_FIRST = 25,
    DK_TOOL_TRIG_LAST = 40
};
typedef struct dk_tool_event_v1 {
    uint32_t kind, scope, control, flags, modifiers, focused;
    int32_t delta;
} dk_tool_event_v1;
enum dk_tool_font { DK_TOOL_LABEL, DK_TOOL_VALUE };
typedef struct dk_tool_canvas_v1 {
    uint32_t width, height;
    void (*text)(int32_t x, int32_t y, uint32_t font, const char *text);
    void (*fill_rect)(int32_t x0, int32_t y0, int32_t x1, int32_t y1, int32_t color);
} dk_tool_canvas_v1;
typedef struct dk_tool_view_desc_v1 {
    uint32_t revision;
    const char *name;
    void *arg;
    int32_t (*event)(void *arg, const dk_tool_event_v1 *event);
    void (*draw)(void *arg, const dk_tool_canvas_v1 *canvas);
    void (*closed)(void *arg);
} dk_tool_view_desc_v1;
/* Optional size extension. The UI adapter supplies a bounded light writer on
 * successful registration. Use only from the owner's UI callbacks, while
 * focused. The adapter restores native indications on focus loss or unload.
 * Bit zero is TRIG 1. Zero masks leave the step keys to the sequencer. */
enum dk_tool_sample_light { DK_TOOL_SAMPLE_OFF, DK_TOOL_SAMPLE_ARM, DK_TOOL_SAMPLE_REC };
typedef void dk_tool_light_fn(dk_tool_view *v, uint32_t sample, uint32_t linked, uint32_t targets);
typedef struct dk_tool_lit_view_v1 {
    dk_tool_view_desc_v1 base;
    dk_tool_light_fn **writer;
} dk_tool_lit_view_v1;
/* name callback: accepted text is valid for the callback only; copy it.
 * NO cancels without a callback. Open the editor on the YES release, since
 * the native editor also accepts names on release. All text is copied. */
/* dk_tool_name_fn and imports are generated from sdk.toml. */
#endif
