/* shot_fade.h: the length of SHOT's two short fades, about 3 ms. One fades out the reading that a turn of PLAY (or a loop that moved out of its pass) left, the other
   a note that a marker ended. Both voices take it from here. */
#ifndef SHOT_FADE_H
#define SHOT_FADE_H

#define SHOT_FADE_BLOCKS 4
#define SHOT_FADE_SAMPLES (SHOT_FADE_BLOCKS * 32)

#endif
