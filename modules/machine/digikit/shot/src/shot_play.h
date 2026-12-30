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

/* Does the sample play backwards? */
int shot_play_reverses(unsigned play);
/* Does the loop begin at LOOP and fade by XFD? */
int shot_play_uses_loop_points(unsigned play);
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
