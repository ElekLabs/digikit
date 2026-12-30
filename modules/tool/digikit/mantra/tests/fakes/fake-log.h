/* A fake dk_log that counts the lines. Include it once in a driver. */
#ifndef FAKE_LOG_H
#define FAKE_LOG_H
#include <stdint.h>

#include <dk/core/log.h>

uint32_t logs;

static inline void fake_log_reset(void)
{
    logs = 0;
}

void dk_log(uint32_t level, const char *msg, uint32_t value)
{
    (void)level;
    (void)msg;
    (void)value;
    ++logs;
}

#endif
