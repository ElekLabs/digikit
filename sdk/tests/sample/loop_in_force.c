/* <dk/peer/loop_in_force.h> against the table loop_in_force_cases.txt (run from the repository root). */
#include <assert.h>
#include <dk/peer/loop_in_force.h>
#include <stdio.h>

int main(void)
{
    FILE *cases = fopen("sdk/tests/sample/loop_in_force_cases.txt", "r");
    char line[256];
    unsigned count = 0, wrong = 0;
    assert(cases);
    while (fgets(line, sizeof line, cases)) {
        dk_loop_in_force now;
        dk_loop_piece asked = {0};
        uint32_t frames, reverse, want;
        int index;
        double rate;
        if (line[0] == '#')
            continue;
        assert(sscanf(line, "%*s %u %u %u | %u %u %u | %u %u %d %lf | %u", &now.first, &now.end,
                      &now.fade, &asked.first, &asked.end, &asked.fade, &frames, &reverse, &index,
                      &rate, &want) == 11);
        const uint32_t got =
            dk_loop_in_force_take(&now, &asked, frames, index, (uint32_t)(rate * 65536), reverse);
        if (got != want || now.fade != want || now.first != asked.first || now.end != asked.end) {
            printf("%sgot %u\n", line, got);
            wrong++;
        }
        count++;
    }
    assert(count);
    fclose(cases);
    return wrong != 0;
}
