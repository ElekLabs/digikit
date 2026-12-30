/**
 * @file dk/platform/host.h
 *
 * The host functions let the computer send SysEx commands to your module.
 *
 * Use `dk_host_register` in `init` with the first command number, the number of commands and your function (`dk_host_cmd_fn`, <dk/shared/handles.h>).
 * The function runs in the MIDI task, so it must be short and must not wait. Do not call the settings or file functions in it: queue that work for `tick`.
 *
 * Limits: the request has at most 160 bytes and the reply at most 879 bytes. The commands must be in a range that the digikit protocol reserves for modules, and must not overlap other registered commands. */
#ifndef DK_HOST_H
#define DK_HOST_H
/* For maintainers: the reserved ranges are [protocol.ranges] of sdk/decl. */
#include <dk/core/module.h>
#endif
