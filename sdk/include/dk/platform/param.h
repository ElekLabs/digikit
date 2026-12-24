/**
 * @file dk/platform/param.h
 *
 * These functions read and write a parameter of your machine after a click of its knob.
 *
 * Use them in a function that you give to `dk_machine_param_on_click`, or in a list that this function opens. The calls are `dk_machine_param_get` and `dk_machine_param_set` (<dk/machines/gen/imports.h>).
 * `word` counts the parameters of your module in the order of declaration. Values are raw: the value in the unit of the parameter times 256. A parameter with the range 0 to 15 has the raw values 0 to 0x0f00.
 *
 * Limits: the calls work only in the UI task, from the click until the page gets its next key or turn. */
#ifndef DK_PARAM_H
#define DK_PARAM_H
/* For maintainers: see docs/design/ui-rules.md. */

#define DK_PARAM_E_STATE                                                                           \
    (-0x10001) /**< called outside a click, or too late: the page got a key or a turn after the click */
#define DK_PARAM_E_ARG                                                                             \
    (-0x10002) /**< a track above 15, or a parameter that the module does not have */
#define DK_PARAM_E_HELD (-0x10003) /**< TRK, FUNC or PAGE is held: nothing was written */

/** `dk_machine_param_get` returns a value from -0x8000 to 0x7fff, or an error below -0x8000. */
#define DK_PARAM_IS_ERROR(v) ((v) < -0x8000)

#endif
