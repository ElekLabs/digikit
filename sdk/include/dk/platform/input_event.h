/* <dk/platform/input_event.h>: the one input event of a module screen. A tool view (`dk_ui_view_set_input`, <dk/platform/ui.h>) and a machine
   canvas page (`dk_machine_page_set_canvas`, <dk/page/page.h>) both receive a `dk_input_event`; the type has nothing of either in it. Hand-written
   (sdk/decl declares calls and handles, not structs).

   `kind` says which fields are set; the others are 0.
   - DK_INPUT_KEY: `control` is a logical key (<dk/shared/keys.h>, the encoder pushes DK_KEY_ENC1 to DK_KEY_ENC8 included) and `flags` are the
     firmware's own flag bits of the key event (below): DK_INPUT_FLAG_DOWN is set for a press and clear for a release.
   - DK_INPUT_ENCODER: a turn. `control` is the control the owner names: for a tool view the encoder, 0 (A) to 7 (H), or DK_INPUT_ENCODER_LEVEL for the
     level encoder; for a machine page the page's local control number that `dk_machine_page_bind_local` bound to the encoder. `delta` is the signed
     number of encoder counts (the count the firmware event carries; the encoders are endless, so a count is the unit of finding 201, and the digikit feels take one count as one detent step) and `coarse` is 1 while the encoder is pushed in (the firmware's coarse turn). `flags` is DK_INPUT_FLAG_FUNC while FUNC is held and no other bit, on every
     page: the firmware's encoder event (id, count and the pushed byte) has no flags, so the pool and the machines service ask core/input's key capture.
   `flags` of a key are the bits the firmware puts in its key event (finding 202 section 1), the same on every device, passed on as they are: nothing is
   timed here. Every other bit is cleared. A release that the system makes up because the view closed with the key down (DK_UI_KEY_SYNTHETIC of the
   `key` callback) has no bit at all: it is not a tap.
   The owner's own state (the track, the parameter values of a page) is not in the event: it comes next to it (`dk_page_state`).
   There is no version or size field: the owner of a surface adds a field only with a new floor of the call that hands the event out. The event is
   valid only during the callback. Callbacks run in the UI task. */
#ifndef DK_INPUT_EVENT_H
#define DK_INPUT_EVENT_H
#include <stdint.h>

/* The kinds (DK_INPUT_KEY, DK_INPUT_ENCODER), the flag bits of `dk_input_event.flags` of a key (DK_INPUT_FLAG_*) and the control of the level encoder
   (DK_INPUT_ENCODER_LEVEL) are declared in sdk/decl and generated into <dk/input/gen/input_consts.h>. The flag bits are also the `flags` of the `key(arg, key, flags)`
   callback of <dk/platform/ui.h> (which may carry other bits and DK_UI_KEY_SYNTHETIC: test only these). */
#include <dk/input/gen/input_consts.h>

typedef struct dk_input_event dk_input_event; /* also declared by <dk/shared/imports.h> */
struct dk_input_event {
    uint32_t kind;    /* DK_INPUT_KEY or DK_INPUT_ENCODER */
    uint32_t control; /* a key, or the encoder or local control */
    uint32_t flags;   /* DK_INPUT_FLAG_* bits (an encoder turn: FUNC only) */
    int32_t delta;    /* DK_INPUT_ENCODER: signed encoder counts */
    uint32_t coarse;  /* DK_INPUT_ENCODER: 1 when the turn is coarse */
};

#endif
