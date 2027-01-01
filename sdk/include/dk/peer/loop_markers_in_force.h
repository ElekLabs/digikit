/**
 * @file dk/peer/loop_markers_in_force.h
 *
 * Which first frame and end a loop of a voice of a peer CPU uses in a block, when the user or a modulation moves them under a note. The frames that are asked for are
 * those of <dk/sample/loop_piece.h>. The voice keeps what is in force in its state.
 *
 * A moved marker counts from the next pass. The pass that plays ends where it was going to end: the far marker (forwards the end, backwards the first frame) holds
 * until the cursor goes round. The place where the next pass begins (the near marker) is taken until the reads reach the seam, and again at the round: a loop no
 * longer than the reads reach is never clear of its seam. A loop that moved wholly out of the pass that plays begins at the next round, and the voice must go to it
 * (`jump`). A loop that a block covers whole is taken at once.
 *
 * The length of the fade over this loop is then <dk/peer/loop_in_force.h>'s to take.
 */
#ifndef DK_PEER_LOOP_MARKERS_IN_FORCE_H
#define DK_PEER_LOOP_MARKERS_IN_FORCE_H
/* For maintainers: the same rule for a SHARC voice is _dk_loop_markers_take (sdk/dsp/sample/loop_markers.inc). Both are tested against
   sdk/tests/sample/loop_markers_in_force_cases.txt. */
#include <dk/peer/loop_in_force.h>
#include <stdint.h>

/** The markers of the pass that plays, in frames. All 0 before the first block of a note, and after a change of direction. */
typedef struct dk_loop_markers {
    uint32_t first; /**< the first frame of the loop */
    uint32_t end;   /**< the frame after its last frame; 0: nothing in force */
    int32_t at;     /**< the frame of the cursor at the last block */
} dk_loop_markers;

/** What a block plays. */
typedef struct dk_loop_markers_block {
    dk_loop_piece piece; /**< `first`, `end` and `fade` of the loop in force */
    uint32_t jump;       /**< 1: the cursor must go to where the loop begins */
} dk_loop_markers_block;

/**
 * Takes the markers that are asked for into those in force, as far as this block can.
 * @param now the markers in force
 * @param asked the loop and the fade that are asked for, made for the direction `reverse`
 * @param frames the number of frames of the sample
 * @param index the frame of the cursor
 * @param rate the frames to move for each value, Q16.16
 * @param reverse 1: the loop plays backwards
 * @param sounding the length of the fade that the last block played
 */
static inline __attribute__((always_inline)) dk_loop_markers_block
dk_loop_markers_take(dk_loop_markers *now, const dk_loop_piece *asked, uint32_t frames,
                     int32_t index, uint32_t rate, uint32_t reverse, uint32_t sounding)
{
    dk_loop_markers_block out = {*asked, 0};
    const int32_t travel = dk_loop_travel(rate);
    const int whole = !now->end || travel + 8 >= (int32_t)(now->end - now->first);
    const int round = reverse ? index > now->at : index < now->at;
    now->at = index;
    if (!whole && round && (asked->first + 2 > now->end || asked->end < now->first + 2)) {
        out.jump = 1; /* the loop moved out of the pass: it begins now */
    } else if (!whole) {
        uint32_t first = now->first, end = now->end;
        const uint32_t zone = sounding > asked->fade ? sounding : asked->fade;
        const int32_t reach = travel + (travel >> 2) + 8; /* the reads run ahead of the cursor */
        if (round) {
            if (reverse)
                first = asked->first;
            else
                end = asked->end;
        }
        if (reverse) {
            if ((round || index - reach > (int32_t)(first + zone)) && asked->end >= first + 2)
                end = asked->end;
        } else if ((round || index + reach < (int32_t)end - (int32_t)zone) &&
                   asked->first + 2 <= end) {
            first = asked->first;
        }
        if (end >= first + 2) {
            const uint32_t half = (end - first) / 2, beside = reverse ? frames - end : first;
            out.piece.first = first;
            out.piece.end = end;
            out.piece.fade = asked->fade < half ? asked->fade : half;
            if (out.piece.fade > beside)
                out.piece.fade = beside;
        }
    }
    now->first = out.piece.first;
    now->end = out.piece.end;
    return out;
}
#endif
