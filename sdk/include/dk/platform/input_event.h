/**
 * @file dk/platform/input_event.h
 *
 * An input event is one key event or encoder turn on a module screen, or one encoder turn on a canvas page.
 *
 * Use it in the `input` function of a module screen (<dk/platform/ui.h>) or of a canvas page (<dk/page/page.h>).
 * `kind` says which members are set. The other members are 0. The event is valid only during the call, which runs in the UI task.
 * The state of your screen, for example the track of a page, is not in the event. */
#ifndef DK_INPUT_EVENT_H
#define DK_INPUT_EVENT_H
/* For maintainers: sdk/decl declares calls and handles, not structs. No version or size field: the owner of a surface adds a field only with a new floor of the call that hands the event out.
   The flag bits are the firmware's own (finding 202 section 1); a release made up at view close (core/input's synthetic up) has none. The encoder counts are those of finding 201. */
#include <stdint.h>

/* The kinds, the flag bits and the number of the level encoder are in <dk/input/gen/input_consts.h>. */
#include <dk/input/gen/input_consts.h>

typedef struct dk_input_event dk_input_event; /* also declared by <dk/shared/imports.h> */
/** One key event or encoder turn. */
struct dk_input_event {
    uint32_t kind; /**< DK_INPUT_KEY or DK_INPUT_ENCODER */
    uint32_t
        control; /**< a key: a `DK_KEY_*` value of <dk/shared/keys.h>. A turn on a screen: the encoder, 0 (A) to 7 (H) or DK_INPUT_ENCODER_LEVEL. A turn on a canvas page: the local control of `dk_machine_page_bind_local` */
    uint32_t
        flags; /**< DK_INPUT_FLAG_* bits. A key has DK_INPUT_FLAG_DOWN when pressed, not when released. A turn has only DK_INPUT_FLAG_FUNC, while FUNC is held. A release that the system makes when a screen closes has no bit */
    int32_t delta;   /**< a turn: the number of encoder counts, with its sign */
    uint32_t coarse; /**< a turn: 1 while the user pushes the encoder in (a coarse turn) */
};

#endif
