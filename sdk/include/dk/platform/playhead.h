/* <dk/platform/playhead.h>: where a voice is playing (dk_playhead_position; dk_playhead_select is the visible page's owner's). Hand-written; the calls are declared in <dk/shared/imports.h>.

   A page that shows a sample marks itself with DK_PAGE_PLAYHEAD (<dk/page/page.h>); the owner of the visible page then publishes the page's track while the page is on screen and redraws it
   about 20 times a second while the voice sounds, once more after it ends. The page reads the position in its draw callback:

     uint32_t frame, slot;
     int32_t s = dk_playhead_position(state->track, &frame, &slot);
     wave.playhead = s == 1 && slot == shown ? &frame : 0;   // sounding: a sample frame; 0 silent; negative: no position (logged once)

   The frame is the voice's cursor, an index into its sample at the sample's own rate: no device detail reaches the page. The slot is the module's own value for the sample the voice plays (SHOT: the
   entry of its pool the voice latched); the runtime carries four bits and does not read them, so a page that shows one sample of several compares the slot with the one it shows and draws the line
   only when they are the same. Either pointer may be null. Only voices that publish a position answer (<dk/host/playhead.h>); a device or voice without a source answers DK_PLAYHEAD_NO_SOURCE. */
#ifndef DK_PLATFORM_PLAYHEAD_H
#define DK_PLATFORM_PLAYHEAD_H

#define DK_PLAYHEAD_NO_SOURCE (-1) /* the audio host of this device has no position source */
#define DK_PLAYHEAD_BAD_TRACK (-2) /* the track is past 15 */
#define DK_PLAYHEAD_NOT_SELECTED                                                                   \
    (-3) /* the track is not the one whose position is published (the page did not ask, or is not on screen) */
#define DK_PLAYHEAD_RANGE                                                                          \
    (-4) /* the voice's cursor is past the last frame a position carries (33,554,431): no place is given */

#endif
