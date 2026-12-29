/**
 * @file dk/platform/sdhc_large.h
 *
 * Large card commands let the firmware move up to 511 KiB to or from the card with one command.
 *
 * Use `dk_sdhc_large_open` in `init`, then `dk_sdhc_large_ctl` to set the switch or read the counters (<dk/sdhc_large/gen/imports.h>).
 * A transfer uses one command when the runtime uses its buffer for card transfers. The buffer must be on a 16-byte boundary, and the length a multiple of 512. Other transfers use 64 KiB pieces.
 *
 * Limits: it needs core/sdhc-large. Without it, `dk_sdhc_large_open` returns DK_E_MISSING and `dk_sdhc_large_ctl` returns 0. */
#ifndef DK_SDHC_LARGE_H
#define DK_SDHC_LARGE_H
#include <dk/core/module.h>
#endif
