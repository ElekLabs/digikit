#ifndef DK_PEER_AUDIO_PLAYHEAD_H
#define DK_PEER_AUDIO_PLAYHEAD_H

/* The playhead of the peer's voices on MAIN (wire.h version 10, peer/payload.h version 4): the one owner of which track's position the receiver publishes. The runtime's `Playhead`
 * (dkrt_abi::playhead, package/playhead.rs) is the only caller; the two functions are symbols of this module that it resolves optionally, as with `peer_audio_events_next`.
 *
 * The owner holds the selection it was given (`wanted`) and applies it to the mailbox word `playhead_select` whenever it finds the mailbox with another value: at the call, and at a read after the
 * receiver started again (it zeroes the word). Every write of the selection also clears the answer. A read hands out the receiver's answer only while the receiver's frame counter moves (peer_link.h
 * `peer_link_beating`), so the answer of a receiver that stopped, restarted or is not up is 0, and the answer of an earlier selection or boot is never read as the new one. The word carries
 * the generation of the selection, which the runtime checks too. */

#include <stdint.h>

/* The track + 1 (bits 0 to 4, 0 for none) whose position the voices publish and the generation of the selection (bits 29, 30): `dkrt_abi::playhead::Selection::wire`. Never fails: the selection is kept and applied when the receiver is up. The same value again is harmless. Returns 0. */
int32_t peer_audio_playhead_select(uint32_t wire);

/* The playhead word the receiver published for the selection in its last frame (with the generation of the selection in bits 29, 30; no active bit: nothing published, or not up). Returns 1 when the word is the receiver's answer for the selection, 0 when there is none (the receiver is not up, or the selection was just applied; the word is 0 then, and is not an answer of generation 0). Never writes `word` when it is NULL. UI task. */
int32_t peer_audio_playhead(uint32_t *word);

#endif
