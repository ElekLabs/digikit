#ifndef SP_POOL_LIFECYCLE_H
#define SP_POOL_LIFECYCLE_H
#include "dkrt_pool_lifecycle.h"

/* A small boot-resident list, not a scheduler or a public extension registry. */
#define SP_LIFECYCLE_CLIENTS 4u
static struct {
    const dkpool_lifecycle *identity;
    dkpool_lifecycle callbacks;
} lifecycle_clients[SP_LIFECYCLE_CLIENTS];
static uint32_t lifecycle_count;

int32_t dkpool_lifecycle_register(const dkpool_lifecycle *participant)
{
    if (!participant || !participant->quiesce || !participant->cleared || clearing ||
        reservations.closed)
        return DKPOOL_E_CONTRACT;
    for (uint32_t i = 0; i < lifecycle_count; ++i)
        if (lifecycle_clients[i].identity == participant) {
            const dkpool_lifecycle *c = &lifecycle_clients[i].callbacks;
            return c->quiesce == participant->quiesce && c->cleared == participant->cleared &&
                           c->context == participant->context
                       ? 0
                       : DKPOOL_E_CONTRACT;
        }
    if (lifecycle_count == SP_LIFECYCLE_CLIENTS)
        return DKPOOL_E_POOL;
    lifecycle_clients[lifecycle_count].identity = participant;
    /* Explicit stores avoid an out-of-line libc copy in the freestanding CF
     * object. Publish the count only after the whole descriptor is present. */
    volatile dkpool_lifecycle *copy = &lifecycle_clients[lifecycle_count].callbacks;
    copy->quiesce = participant->quiesce;
    copy->cleared = participant->cleared;
    copy->context = participant->context;
    ++lifecycle_count;
    return 0;
}

static void lifecycle_quiesce(void)
{
    for (uint32_t i = 0; i < lifecycle_count; ++i) {
        dkpool_lifecycle *c = &lifecycle_clients[i].callbacks;
        c->quiesce(c->context);
    }
}

static void lifecycle_cleared(void)
{
    for (uint32_t i = 0; i < lifecycle_count; ++i) {
        dkpool_lifecycle *c = &lifecycle_clients[i].callbacks;
        c->cleared(c->context);
    }
}
#endif
