/* <dk/sample/loop_piece.h> against the table loop_piece_cases.txt (run from the repository root). */
#include <assert.h>
#include <dk/sample/loop_piece.h>
#include <stdio.h>

int main(void)
{
    FILE *cases = fopen("sdk/tests/sample/loop_piece_cases.txt", "r");
    char line[256];
    unsigned count = 0;
    assert(cases);
    while (fgets(line, sizeof line, cases)) {
        dk_loop_input in;
        dk_loop_piece want;
        if (line[0] == '#')
            continue;
        assert(sscanf(line, "%u %u %u %u %u %u %d %u %u %u %u %u", &in.start, &in.end, &in.loop,
                      &in.frames, &in.least, &in.amount, &in.reverse, &want.first, &want.end,
                      &want.fade, &want.in_first, &want.out_first) == 12);
        dk_loop_piece got = dk_loop_piece_of(&in);
        if (got.first != want.first || got.end != want.end || got.fade != want.fade ||
            got.in_first != want.in_first || got.out_first != want.out_first) {
            printf("%sgot %u %u %u %u %u\n", line, got.first, got.end, got.fade, got.in_first,
                   got.out_first);
            return 1;
        }
        count++;
    }
    assert(count);
    fclose(cases);
    return 0;
}
