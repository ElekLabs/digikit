/* DT2 adapter-to-adapter contract, not an SDK API. core/sample-pool owns the
 * reservation table. A lease protects a stock row from other participating
 * adapters before their asynchronous loader jobs start. It does not own PCM,
 * authorize freeing a stock block, or make a stock voice safe to retire.
 *
 * Lease operations run in the UI task; the native whole-clear coordinator
 * may close admission from its caller task. Reserve before queueing work; begin/end bracket
 * every queued request, including cancellation and cleanup. Give back a lease
 * only after its work drained and the native row is empty. Tokens never wrap or
 * restart after a project clear. An old completion cannot release a new lease.
 * The whole-clear hook must close admission, drain workers/readers, execute the
 * native clear, then reopen. Closing this table alone does not drain firmware.
 */
#ifndef DKRT_SAMPLE_SLOTS_H
#define DKRT_SAMPLE_SLOTS_H
#include <stdint.h>

#define DKSLOTS_FILE 1u
#define DKSLOTS_CAPTURE 2u

typedef struct dkslots_lease {
    uint32_t slot;
    uint32_t owner;
    uint32_t token;
} dkslots_lease;

/* Inclusive range, descending preference. Checks both durable project keys
 * and the RAM cache; bank OFF rows are never usable. out unchanged on failure. */
int32_t dkslots_claim(uint32_t owner, uint32_t first, uint32_t last, dkslots_lease *out);
int32_t dkslots_check(const dkslots_lease *lease);
/* cleanup=1 permits release/drain work after admission closes; never a load. */
int32_t dkslots_begin(const dkslots_lease *lease, uint32_t cleanup);
int32_t dkslots_end(const dkslots_lease *lease);
int32_t dkslots_release(const dkslots_lease *lease);
void dkslots_close(void);
/* 0 only when no admitted asynchronous operation remains. */
int32_t dkslots_drained(void);
/* Call only after native whole-clear returned. Refuses outstanding jobs and
 * any still-loaded reserved row; failure leaves admission closed. */
int32_t dkslots_after_clear(void);
#endif
