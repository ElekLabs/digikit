/* Internal DT2 pool contract for boot-resident adapters, not content modules.
 * Register before admitting any work. The descriptor and context live until
 * reboot; registration is idempotent, bounded, and refused during a clear.
 * There is deliberately no unregister/hot-unload protocol.
 *
 * quiesce runs after pool admission closes, before stock frees backing. It
 * cancels intent and waits for its actual workers/readers to drain; returning
 * with an outstanding reader violates this contract. It must not wait for a
 * UI completion, reopen admissions, or recursively clear the pool.
 * cleared runs on the UI task after stock clear, old job completions and lease
 * invalidation, while new admission is still closed. It retires metadata only.
 */
#ifndef DKRT_POOL_LIFECYCLE_H
#define DKRT_POOL_LIFECYCLE_H
#include <stdint.h>

typedef struct dkpool_lifecycle {
    void (*quiesce)(void *context);
    void (*cleared)(void *context);
    void *context;
} dkpool_lifecycle;

/* 0 on success; a DKPOOL_E_* on invalid descriptor, closed admission or full
 * registration table. Failure never installs a partial participant. */
int32_t dkpool_lifecycle_register(const dkpool_lifecycle *participant);
#endif
