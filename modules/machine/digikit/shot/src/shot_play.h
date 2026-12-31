/* shot_play.h: what a PLAY mode of SHOT means. The one owner of these rules for the pages and the voices.

   REV.L and FWD.L are the loops of older projects: they loop START .. END and ignore LOOP and XFD. REV.L+ and FWD.L+ loop from LOOP and fade by XFD; the screen shows
   them with the names of the old ones. The knob offers the new ones only: src/module.c declares the old ones retired, and the machines service carries that out.
   4 and 5 are no modes: they play as FWD, so that an LFO or CC that pushes FWD up by one or two units changes nothing, as before there were loops above FWD. */
#ifndef SHOT_PLAY_H
#define SHOT_PLAY_H

typedef enum shot_play {
    SHOT_PLAY_REV = 0,
    SHOT_PLAY_REV_LOOP = 1,
    SHOT_PLAY_FWD_LOOP = 2,
    SHOT_PLAY_FWD = 3,
    SHOT_PLAY_REV_LOOP_PLUS = 6,
    SHOT_PLAY_FWD_LOOP_PLUS = 7
} shot_play;

/* The mode a PLAY value (the word's units) plays. Inline, like `shot_loop_words_of`; the SHARC voice has the same rule. */
static inline unsigned shot_play_of(unsigned value)
{
    if (value >= SHOT_PLAY_FWD_LOOP_PLUS)
        return SHOT_PLAY_FWD_LOOP_PLUS;
    return value == SHOT_PLAY_REV_LOOP_PLUS || value <= SHOT_PLAY_FWD ? value : SHOT_PLAY_FWD;
}

/* Does the sample play backwards? Inline, like `shot_loop_words_of`: a voice links no other object of the module. */
static inline int shot_play_reverses(unsigned play)
{
    return play == SHOT_PLAY_REV || play == SHOT_PLAY_REV_LOOP || play == SHOT_PLAY_REV_LOOP_PLUS;
}
/* Is the sample played in a loop? Inline, like `shot_loop_words_of`: a voice links no other object of the module. */
static inline int shot_play_loops(unsigned play)
{
    return play != SHOT_PLAY_REV && play != SHOT_PLAY_FWD;
}
/* Does the loop begin at LOOP and fade by XFD? Inline, like `shot_loop_words_of`: a voice links no other object of the module. */
static inline int shot_play_uses_loop_points(unsigned play)
{
    return play == SHOT_PLAY_REV_LOOP_PLUS || play == SHOT_PLAY_FWD_LOOP_PLUS;
}

/* The LOOP and XFD words that count under `play`, both 0 in a mode that ignores them. The pages and the peer voice use it; the SHARC voice has the same rule. */
typedef struct shot_loop_words {
    int loop, fade;
} shot_loop_words;
static inline shot_loop_words shot_loop_words_of(unsigned play, int loop, int fade)
{
    int uses = shot_play_uses_loop_points(play);
    shot_loop_words words = {uses ? loop : 0, uses ? fade : 0};
    return words;
}
/* The mode whose name and mark the screen shows for `play`. */
unsigned shot_play_shown(unsigned play);

#endif
