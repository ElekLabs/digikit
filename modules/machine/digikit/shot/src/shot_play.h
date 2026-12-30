/* shot_play.h: what a PLAY mode of SHOT means, and the switch of an old loop. The one owner of these rules for the pages; the voices decode the same numbers
   (src/voice/shot_voice.h).

   REV.L and FWD.L are the loops of older projects: they loop START .. END and ignore LOOP and XFD. REV.L+ and FWD.L+ loop from LOOP and fade by XFD; the screen shows them with
   the names of the old ones. No voice plays them yet, so PLAY does not reach them (its largest value is SHOT_PLAY_FWD). */
#ifndef SHOT_PLAY_H
#define SHOT_PLAY_H

typedef enum shot_play {
    SHOT_PLAY_REV = 0,
    SHOT_PLAY_REV_LOOP = 1,
    SHOT_PLAY_FWD_LOOP = 2,
    SHOT_PLAY_FWD = 3,
    SHOT_PLAY_REV_LOOP_PLUS = 4,
    SHOT_PLAY_FWD_LOOP_PLUS = 5
} shot_play;

/* Does the sample play backwards? Inline, like `shot_loop_words_of`: a voice links no other object of the module. */
static inline int shot_play_reverses(unsigned play)
{
    return play == SHOT_PLAY_REV || play == SHOT_PLAY_REV_LOOP || play == SHOT_PLAY_REV_LOOP_PLUS;
}
/* Does the loop begin at LOOP and fade by XFD? Inline, like `shot_loop_words_of`: a voice links no other object of the module. */
static inline int shot_play_uses_loop_points(unsigned play)
{
    return play == SHOT_PLAY_REV_LOOP_PLUS || play == SHOT_PLAY_FWD_LOOP_PLUS;
}

/* The LOOP and XFD words that count under `play`, both 0 in a mode that ignores them. The pages use it; the voices take LOOP and XFD through it when they are joined. */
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
/* The mode after the user turned PLAY to `turned`: a loop is the one that uses LOOP and XFD. */
unsigned shot_play_turned(unsigned turned);

/* What a turn of LOOP or of XFD does to the other settings. `other_to_zero`: the knob that was not turned goes to 0, so that the loop sounds as it did but for the turn. */
typedef struct shot_play_switch {
    unsigned play;
    int other_to_zero;
} shot_play_switch;
/* The switch when LOOP or XFD is turned while PLAY is `play`: an old loop becomes the new one, any other mode stays. */
shot_play_switch shot_play_loop_turned(unsigned play);

#endif
