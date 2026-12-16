/* <dk/platform/playhead.h>: where a voice is playing (dk_playhead_position; dk_playhead_select is the visible page's owner's). Hand-written; the calls are declared in <dk/gen/imports.h>.

   A page that shows a sample marks itself with DK_PAGE_PLAYHEAD (<dk/page/page.h>); the owner of the visible page then publishes the page's track while the page is on screen and redraws it
   about 20 times a second while the voice sounds, once more after it ends. The page reads the position in its draw callback:

     uint32_t frame;
     int32_t s = dk_playhead_position(state->track, &frame);
     wave.playhead = s == 1 ? &frame : 0;     // sounding: a sample frame; 0 silent; negative: no position (logged once)

   The frame is the voice's cursor, an index into its sample at the sample's own rate: no device detail reaches the page. It does not say which sample sounds: a page that shows one sample of
   several (SHOT's slots) keeps the slot it showed when the voice began to sound (sample_view.h) and draws the line only for that one. Only voices that publish a position answer
   (<dk/host/playhead.h>); a device or voice without a source answers DK_PLAYHEAD_NO_SOURCE. */
#ifndef DK_PLATFORM_PLAYHEAD_H
#define DK_PLATFORM_PLAYHEAD_H

#define DK_PLAYHEAD_NO_SOURCE (-1) /* the audio host of this device has no position source */
#define DK_PLAYHEAD_BAD_TRACK (-2) /* the track is past 15 */
#define DK_PLAYHEAD_NOT_SELECTED                                                                   \
    (-3) /* the track is not the one whose position is published (the page did not ask, or is not on screen) */

#endif
