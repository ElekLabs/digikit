#include <assert.h>
#include <string.h>
#include "cf/slot_reservations.h"

static sps_table table;
static uint32_t cache[SPS_ROWS * 4], durable[SPS_ROWS * 4];

static int32_t claim(uint32_t owner, uint32_t first, uint32_t last, dkslots_lease *lease)
{
    return sps_claim(&table, owner, first, last, cache, durable, lease);
}

static void queued(void)
{
    dkslots_lease file, capture, failed = {99, 99, 99};
    assert(claim(DKSLOTS_FILE, 1008, 1023, &file) == 0);
    assert(sps_begin(&table, &file, 0) == 0);
    /* Nothing has reached the native cache yet. The queued file load still
     * excludes the recorder and cannot be freed by cancellation alone. */
    assert(claim(DKSLOTS_CAPTURE, file.slot, file.slot, &failed) == DKPOOL_E_POOL);
    assert(failed.token == 99 && failed.slot == 99 && failed.owner == 99);
    assert(claim(DKSLOTS_CAPTURE, 1008, 1023, &capture) == 0);
    assert(capture.slot != file.slot);
    assert(sps_release(&table, &file, cache) == DKPOOL_E_CONTRACT);
    assert(sps_end(&table, &file) == 0);
    assert(sps_release(&table, &file, cache) == 0);
    assert(sps_find(&table, &capture));
}

static void occupied(void)
{
    dkslots_lease lease;
    durable[1023 * 4] = 7; /* stock project sample, currently not loaded */
    cache[1022 * 4] = 8;   /* stock runtime sample */
    assert(claim(DKSLOTS_CAPTURE, 1022, 1023, &lease) == DKPOOL_E_POOL);
    assert(claim(DKSLOTS_FILE, 1008, 1023, &lease) == 0 && lease.slot == 1021);
    assert(claim(DKSLOTS_CAPTURE, 128, 128, &lease) == DKPOOL_E_POOL); /* bank OFF */
    assert(durable[1023 * 4] == 7 && cache[1022 * 4] == 8);
}

static void stale(void)
{
    dkslots_lease a, b, wrong;
    assert(claim(DKSLOTS_FILE, 1023, 1023, &a) == 0);
    assert(sps_release(&table, &a, cache) == 0);
    assert(claim(DKSLOTS_CAPTURE, 1023, 1023, &b) == 0);
    assert(a.token != b.token && a.slot == b.slot);
    wrong = b;
    wrong.owner = DKSLOTS_FILE;
    assert(sps_begin(&table, &wrong, 0) == DKPOOL_E_LOST);
    assert(sps_release(&table, &a, cache) == DKPOOL_E_LOST);
    assert(sps_begin(&table, &b, 0) == 0);
    assert(sps_end(&table, &a) == DKPOOL_E_LOST);
    assert(sps_release(&table, &b, cache) == DKPOOL_E_CONTRACT);
    assert(sps_end(&table, &b) == 0);
    assert(sps_end(&table, &b) == DKPOOL_E_CONTRACT);
}

static void backing(void)
{
    dkslots_lease lease, next;
    assert(claim(DKSLOTS_CAPTURE, 1023, 1023, &lease) == 0);
    assert(sps_begin(&table, &lease, 0) == 0);
    cache[lease.slot * 4] = 17; /* loader published, then caller cancelled */
    assert(sps_end(&table, &lease) == 0);
    assert(sps_release(&table, &lease, cache) == DKPOOL_E_CONTRACT);
    /* A refused cleanup job still owns its native backing. */
    assert(sps_begin(&table, &lease, 1) == 0);
    assert(sps_end(&table, &lease) == 0);
    assert(sps_release(&table, &lease, cache) == DKPOOL_E_CONTRACT);
    assert(claim(DKSLOTS_FILE, 1023, 1023, &next) == DKPOOL_E_POOL);
    assert(sps_begin(&table, &lease, 1) == 0);
    cache[lease.slot * 4] = UINT32_MAX; /* actual native release */
    assert(sps_release(&table, &lease, cache) == DKPOOL_E_CONTRACT);
    assert(sps_end(&table, &lease) == 0);
    assert(sps_release(&table, &lease, cache) == 0);
    assert(claim(DKSLOTS_FILE, 1023, 1023, &next) == 0);
}

static void clear(void)
{
    dkslots_lease a, b, next;
    assert(claim(DKSLOTS_CAPTURE, 1023, 1023, &a) == 0);
    assert(claim(DKSLOTS_FILE, 1022, 1022, &b) == 0);
    assert(sps_after_clear(&table, cache) == DKPOOL_E_CONTRACT);
    assert(sps_begin(&table, &a, 0) == 0);
    table.closed = 1;
    assert(claim(DKSLOTS_FILE, 1, 1023, &next) == DKPOOL_E_CONTRACT);
    assert(sps_begin(&table, &b, 0) == DKPOOL_E_CONTRACT);
    assert(sps_drained(&table) == DKPOOL_E_CONTRACT);
    assert(sps_after_clear(&table, cache) == DKPOOL_E_CONTRACT);
    assert(sps_find(&table, &a) && sps_find(&table, &b));
    assert(sps_begin(&table, &b, 1) == 0); /* cleanup can still drain */
    assert(sps_end(&table, &a) == 0);
    assert(sps_after_clear(&table, cache) == DKPOOL_E_CONTRACT);
    assert(sps_end(&table, &b) == 0);
    cache[b.slot * 4] = 7;
    assert(sps_drained(&table) == 0);
    assert(sps_after_clear(&table, cache) == DKPOOL_E_CONTRACT);
    assert(table.closed && sps_find(&table, &a)); /* failure is atomic */
    cache[b.slot * 4] = UINT32_MAX;
    assert(sps_after_clear(&table, cache) == 0);
    assert(!sps_find(&table, &a) && !sps_find(&table, &b));
    assert(claim(DKSLOTS_FILE, 1023, 1023, &next) == 0);
    assert(next.token > a.token && next.token > b.token);
    assert(sps_end(&table, &a) == DKPOOL_E_LOST);
}

static void exhaustion(void)
{
    dkslots_lease all[SPS_CAPACITY], lease;
    for (uint32_t i = 0; i < SPS_CAPACITY; ++i)
        assert(claim(i % 2 ? DKSLOTS_FILE : DKSLOTS_CAPTURE, 1, 1023, &all[i]) == 0);
    assert(claim(DKSLOTS_CAPTURE, 1, 1023, &lease) == DKPOOL_E_POOL);
    assert(sps_release(&table, &all[11], cache) == 0);
    assert(claim(DKSLOTS_FILE, 1, 1023, &lease) == 0);
    table.issued = UINT32_MAX;
    assert(sps_release(&table, &lease, cache) == 0);
    assert(claim(DKSLOTS_FILE, 1, 1023, &lease) == DKPOOL_E_CONTRACT);
    assert(sps_find(&table, &all[0]));
}

static void invalid(void)
{
    dkslots_lease out = {5, 5, 5};
    assert(claim(0, 1, 1023, &out) == DKPOOL_E_CONTRACT);
    assert(claim(1, 0, 1023, &out) == DKPOOL_E_CONTRACT);
    assert(claim(1, 1, 1024, &out) == DKPOOL_E_CONTRACT);
    assert(claim(1, 5, 4, &out) == DKPOOL_E_CONTRACT);
    assert(claim(1, 1, 1023, 0) == DKPOOL_E_CONTRACT);
    assert(sps_claim(&table, 1, 1, 1023, cache, 0, &out) == DKPOOL_E_CONTRACT);
    assert(out.slot == 5 && out.owner == 5 && out.token == 5 && table.issued == 0);
}

int main(int argc, char **argv)
{
    assert(argc == 2);
    memset(cache, 0xff, sizeof cache);
    memset(durable, 0xff, sizeof durable);
    if (!strcmp(argv[1], "queued"))
        queued();
    else if (!strcmp(argv[1], "occupied"))
        occupied();
    else if (!strcmp(argv[1], "stale"))
        stale();
    else if (!strcmp(argv[1], "backing"))
        backing();
    else if (!strcmp(argv[1], "clear"))
        clear();
    else if (!strcmp(argv[1], "exhaustion"))
        exhaustion();
    else if (!strcmp(argv[1], "invalid"))
        invalid();
    else
        assert(0);
    return 0;
}
