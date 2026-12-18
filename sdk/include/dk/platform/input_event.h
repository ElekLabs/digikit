/* <dk/platform/input_event.h>: the one input event of a module screen. A tool view (`dk_ui_view_set_input`, <dk/platform/ui.h>) and a machine
   canvas page (`dk_machine_page_set_canvas`, <dk/page/page.h>) both receive a `dk_input_event`; the type has nothing of either in it. Hand-written
   (sdk/decl declares calls and handles, not structs).

   `kind` says which fields are set; the others are 0.
   - DK_INPUT_KEY: `control` is a logical key (<dk/shared/keys.h>, the encoder pushes DK_KEY_ENC1 to DK_KEY_ENC8 included) and `pressed` is 1 for a
     press, 0 for a release.
   - DK_INPUT_ENCODER: a turn. `control` is the control the owner names: for a tool view the encoder, 0 (A) to 7 (H); for a machine page the page's
     local control number that `dk_machine_page_bind_local` bound to the encoder. `delta` is the signed number of encoder counts (the count the firmware
     event carries; the encoders are endless, so a count is the unit of finding 201, and the digikit feels take one count as one detent step) and
     `coarse` is 1 while the encoder is pushed in (the firmware's coarse turn).
   The owner's own state (the track, the parameter values of a page) is not in the event: it comes next to it (`dk_page_state`).
   There is no version or size field: the owner of a surface adds a field only with a new floor of the call that hands the event out. The event is
   valid only during the callback. Callbacks run in the UI task. */
#ifndef DK_INPUT_EVENT_H
#define DK_INPUT_EVENT_H
#include <stdint.h>

typedef enum dk_input_kind {
    DK_INPUT_KEY = 1,
    DK_INPUT_ENCODER = 2,
} dk_input_kind;

typedef struct dk_input_event dk_input_event; /* also declared by <dk/shared/imports.h> */
struct dk_input_event {
    uint32_t kind;    /* dk_input_kind */
    uint32_t control; /* a key, or the encoder or local control */
    uint32_t pressed; /* DK_INPUT_KEY: 1 press, 0 release */
    int32_t delta;    /* DK_INPUT_ENCODER: signed encoder counts */
    uint32_t coarse;  /* DK_INPUT_ENCODER: 1 when the turn is coarse */
};

#endif
