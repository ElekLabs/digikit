/**
 * @file dk/platform/param.h
 *
 * The errors of `dk_machine_page_set_turn_scale` (<dk/machines/gen/imports.h>).
 *
 * To read and set the value of a parameter, use <dk/platform/parameters.h>. */
#ifndef DK_PARAM_H
#define DK_PARAM_H
/* For maintainers: see docs/design/parameter-access.md. */

#define DK_PARAM_E_STATE (-0x10001) /**< the machines service is not there */
#define DK_PARAM_E_ARG (-0x10002)   /**< an encoder above 7, or a scale out of 1 to 256 */

#endif
