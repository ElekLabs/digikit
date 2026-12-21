/* Shared stock-row admission. Firmware-free policy, exercised by the host
 * lifecycle cases; the device adapter supplies the real key arrays. */
#ifndef SP_SLOT_RESERVATIONS_H
#define SP_SLOT_RESERVATIONS_H
#include <stdint.h>
#include "dkrt_pool.h"
#include "dkrt_sample_slots.h"

#define SPS_ROWS 1024u
#define SPS_CAPACITY 64u

typedef struct sps_entry {
    dkslots_lease lease;
    uint32_t pending;
} sps_entry;

typedef struct sps_table {
    sps_entry entries[SPS_CAPACITY];
    uint32_t issued;
    volatile uint32_t closed; /* native clear may close admission from another task */
} sps_table;

static inline sps_entry *sps_find(sps_table *table, const dkslots_lease *lease)
{
    if (!lease || !lease->owner || !lease->token)
        return 0;
    for (uint32_t i = 0; i < SPS_CAPACITY; ++i) {
        sps_entry *e = &table->entries[i];
        if (e->lease.slot == lease->slot && e->lease.owner == lease->owner &&
            e->lease.token == lease->token)
            return e;
    }
    return 0;
}

static inline int sps_held(const sps_table *table, uint32_t slot)
{
    for (uint32_t i = 0; i < SPS_CAPACITY; ++i)
        if (table->entries[i].lease.token && table->entries[i].lease.slot == slot)
            return 1;
    return 0;
}

static inline int32_t sps_claim(sps_table *table, uint32_t owner, uint32_t first, uint32_t last,
                                const uint32_t *cache, const uint32_t *durable, dkslots_lease *out)
{
    sps_entry *free = 0;
    if (!owner || !out || !cache || !durable || !first || first > last || last >= SPS_ROWS)
        return DKPOOL_E_CONTRACT;
    if (table->closed || table->issued == UINT32_MAX)
        return DKPOOL_E_CONTRACT;
    for (uint32_t i = 0; i < SPS_CAPACITY; ++i)
        if (!table->entries[i].lease.token) {
            free = &table->entries[i];
            break;
        }
    if (!free)
        return DKPOOL_E_POOL;
    for (uint32_t slot = last; slot >= first; --slot) {
        if (!(slot & 127u) || cache[slot * 4] != UINT32_MAX || durable[slot * 4] != UINT32_MAX ||
            sps_held(table, slot))
            continue;
        free->lease.slot = slot;
        free->lease.owner = owner;
        free->lease.token = ++table->issued;
        free->pending = 0;
        out->slot = free->lease.slot;
        out->owner = free->lease.owner;
        out->token = free->lease.token;
        return 0;
    }
    return DKPOOL_E_POOL;
}

static inline int32_t sps_begin(sps_table *table, const dkslots_lease *lease, uint32_t cleanup)
{
    sps_entry *e = sps_find(table, lease);
    if (!e)
        return DKPOOL_E_LOST;
    if ((table->closed && !cleanup) || e->pending == UINT32_MAX)
        return DKPOOL_E_CONTRACT;
    ++e->pending;
    return 0;
}

static inline int32_t sps_end(sps_table *table, const dkslots_lease *lease)
{
    sps_entry *e = sps_find(table, lease);
    if (!e)
        return DKPOOL_E_LOST;
    if (!e->pending)
        return DKPOOL_E_CONTRACT;
    --e->pending;
    return 0;
}

static inline int32_t sps_release(sps_table *table, const dkslots_lease *lease,
                                  const uint32_t *cache)
{
    sps_entry *e = sps_find(table, lease);
    if (!e)
        return DKPOOL_E_LOST;
    if (!cache || e->pending || cache[e->lease.slot * 4] != UINT32_MAX)
        return DKPOOL_E_CONTRACT;
    e->lease.token = 0;
    return 0;
}

static inline int32_t sps_drained(const sps_table *table)
{
    for (uint32_t i = 0; i < SPS_CAPACITY; ++i)
        if (table->entries[i].pending)
            return DKPOOL_E_CONTRACT;
    return 0;
}

static inline int32_t sps_after_clear(sps_table *table, const uint32_t *cache)
{
    if (!table->closed || !cache || sps_drained(table))
        return DKPOOL_E_CONTRACT;
    /* Validate everything before invalidating anything. */
    for (uint32_t i = 0; i < SPS_CAPACITY; ++i)
        if (table->entries[i].lease.token && cache[table->entries[i].lease.slot * 4] != UINT32_MAX)
            return DKPOOL_E_CONTRACT;
    for (uint32_t i = 0; i < SPS_CAPACITY; ++i)
        table->entries[i].lease.token = 0;
    table->closed = 0;
    return 0;
}
#endif
