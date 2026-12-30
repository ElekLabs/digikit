/**
 * @file dk/platform/playhead.h
 *
 * The playhead functions tell where the voice of a track plays in its sample.
 *
 * Use them to draw the play position on a page that shows a sample. Give the page the flag DK_PAGE_PLAYHEAD (<dk/page/page.h>). The page is then drawn about 20 times a second while the voice sounds, and one time after it ends.
 * In the draw function, call `dk_playhead_position` (<dk/runtime/gen/imports.h>):
 *
 *   uint32_t frame, slot;
 *   int32_t s = dk_playhead_position(state->track, &frame, &slot);
 *   wave.playhead = s == 1 && slot == shown ? &frame : 0;
 *
 * The frame is a position in the sample, at the rate of the sample. The slot is the number of the sample that the voice plays, as your module gave it (0 to 15). Draw the line only when it is the sample that you show.
 *
 * Limits: only the page on the screen gets positions, and only from voices that publish them. */
#ifndef DK_PLATFORM_PLAYHEAD_H
#define DK_PLATFORM_PLAYHEAD_H
/* For maintainers: the owner of the visible page selects the track (dk_playhead_select). The runtime carries four bits of slot and does not read them. SHOT publishes the pool entry its voice latched.
   Sources publish through <dk/host/playhead.h>. */

#define DK_PLAYHEAD_NO_SOURCE (-1) /**< this device cannot give a position */
#define DK_PLAYHEAD_BAD_TRACK (-2) /**< not used: a track above 15 gives DK_PLAYHEAD_NOT_SELECTED */
#define DK_PLAYHEAD_NOT_SELECTED                                                                   \
    (-3) /**< the position is not published for this track: the page has no DK_PAGE_PLAYHEAD or is not on the screen */
#define DK_PLAYHEAD_RANGE                                                                          \
    (-4) /**< the position is after frame 33,554,431, the last that can be given */

#endif
