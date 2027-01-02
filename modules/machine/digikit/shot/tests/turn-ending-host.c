/* src/voice/peer/turn.h and ending.h against the table turn_ending_cases.txt (its path is the argument). */
#include <assert.h>
#include <stdio.h>
#include <string.h>
#include "shot_play.h"
#include "voice/peer/ending.h"
#include "voice/peer/turn.h"

int main(int argc, char **argv)
{
    FILE *cases;
    char line[256], kind[8], name[64];
    unsigned count = 0, wrong = 0;
    assert(argc == 2);
    cases = fopen(argv[1], "r");
    assert(cases);
    while (fgets(line, sizeof line, cases)) {
        unsigned play, playing, done, ending, fading, want, leaves;
        int index, lo, hi, last, travel;
        if (line[0] == '#')
            continue;
        assert(sscanf(line, "%7s %63s", kind, name) == 2);
        if (!strcmp(kind, "turn")) {
            assert(sscanf(line, "%*s %*s | %u %u %u %u %u | %u %u", &play, &playing, &done, &ending,
                          &fading, &want, &leaves) == 7);
            const shot_turned got = shot_turn(shot_play_of(play), playing, done, ending, fading);
            if (got.mode != want || got.leaves != leaves) {
                printf("%sgot %u %u\n", line, got.mode, got.leaves);
                wrong++;
            }
        } else {
            assert(sscanf(line, "%*s %*s | %u %d %d %d %d %d | %u", &play, &index, &lo, &hi, &last,
                          &travel, &want) == 7);
            const uint32_t got = shot_ends(shot_play_reverses(play), index, lo, hi, last, travel);
            if (got != want) {
                printf("%sgot %u\n", line, got);
                wrong++;
            }
        }
        count++;
    }
    assert(count);
    fclose(cases);
    return wrong != 0;
}
