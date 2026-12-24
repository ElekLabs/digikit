/**
 * @file dk/core/log.h
 *
 * The log functions add a message to the log of the runtime.
 *
 * Use `dk_log(level, "message", value)` to record what your module does. You give a level, a message and one number. The log keeps the first 23 characters of the message.
 * When the debug module is loaded, the message is also in its log, with your module as the source. Errors are kept even when debug is off.
 * `dk_log_event(kind, flags, a)` adds a typed event, as the runtime does. <dk/shared/log_kinds.h> has the kinds.
 * You can call both from any task, but not from an interrupt. The levels are `DK_LOG_ERROR`, `DK_LOG_WARN`, `DK_LOG_INFO`, `DK_LOG_DEBUG` and `DK_LOG_TRACE`.
 */
#ifndef DK_LOG_H
#define DK_LOG_H
#include <dk/core/module.h>

#define DK_LOG_ERROR 0u
#define DK_LOG_WARN 1u
#define DK_LOG_INFO 2u
#define DK_LOG_DEBUG 3u
#define DK_LOG_TRACE 4u

#endif
