/* <dk/peer/loop_markers_in_force.h> against the table loop_markers_in_force_cases.txt (run from the repository root). */
#include <assert.h>
#include <dk/peer/loop_markers_in_force.h>
#include <stdio.h>

int main(void)
{
    FILE *cases = fopen("sdk/tests/sample/loop_markers_in_force_cases.txt", "r");
    char line[256];
    unsigned count = 0, wrong = 0;
    assert(cases);
    while (fgets(line, sizeof line, cases)) {
        dk_loop_markers now;
        dk_loop_piece asked = {0}, want = {0};
        uint32_t sounding, frames, reverse, jump;
        int index;
        double rate;
        if (line[0] == '#')
            continue;
        assert(sscanf(line, "%*s %u %u %d | %u %u %u | %u %u %u %d %lf | %u %u %u %u", &now.first,
                      &now.end, &now.at, &asked.first, &asked.end, &asked.fade, &sounding, &frames,
                      &reverse, &index, &rate, &want.first, &want.end, &want.fade, &jump) == 15);
        const dk_loop_markers_block got = dk_loop_markers_take(
            &now, &asked, frames, index, (uint32_t)(rate * 65536), reverse, sounding);
        if (got.piece.first != want.first || got.piece.end != want.end ||
            got.piece.fade != want.fade || got.jump != jump || now.first != want.first ||
            now.end != want.end || now.at != index) {
            printf("%sgot %u %u %u %u\n", line, got.piece.first, got.piece.end, got.piece.fade,
                   got.jump);
            wrong++;
        }
        count++;
    }
    assert(count);
    fclose(cases);
    return wrong != 0;
}
