#ifndef DK_PEER_AUDIO_PEER_RECONCILE_H
#define DK_PEER_AUDIO_PEER_RECONCILE_H

/* PeerReconcile: bring a peer that started again (a new epoch, peer_link.h) to the state the MAIN-side owners hold. Reconcile, not replay: each owner re-applies what it holds with
 * operations that are idempotent on a fresh peer, never the log of what it once did.
 *   voice host   installs again every type it holds from the payload and ranges it kept (voice_host.h), in slot order.
 *   sample store gives up the pool entries it held: the PCM of a published sample is not on MAIN, so the entries are empty after the restart and the chunks of the old epoch in the
 *                pump's ring are dropped. The samples service sees the table's epoch change and loads each entry again from its card file (peer_link_ready_epoch).
 * PeerLink calls `begin` once on entering RECOVERING and `step` on every poll until it answers DK_OK. */

#include <stdint.h>

/* Synchronous: abandon what was in flight under the old epoch, rewind the calls of the owners to restart in the new epoch, drop the queued chunks. */
void peer_reconcile_begin(void);
/* DK_OK: the owners are in sync. DK_VH_LOADING (1): not yet. Negative: refused. */
int32_t peer_reconcile_step(void);

#endif
