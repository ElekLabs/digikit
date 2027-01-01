/* Prints the steps that track 0 plays in passes 0 to 7 with a script that reads ctx.previous,
 * 12 steps long. Its first param goes from 1 to 2 in pass 3, while a job runs. */
#undef NDEBUG
#define FAKE_JOBS_REAL_VM
#include "fakes/fake-module.h"

#include <stdio.h>

#include "fakes/fake-card-files.h"
#include "generator/script_reader.h"

#define SCRIPT "My script"

int main(int argc, char **argv)
{
    open_card(argc, argv);
    put_file(SCRIPT ".script", "previous.script");
    reset();
    load();
    while (!script_reader_revision())
        ui_ticks(1);
    track_steps = 12;
    set_track(0, 1, SCRIPT, 1);
    ui_ticks(2);
    for (uint32_t pass = 0; pass < 8u; ++pass) {
        send_pass_event(pass, 0u);
        uint32_t playing;
        uint8_t mask[GENERATOR_MASK_BYTES];
        assert(mantra_current_steps(0, &playing, mask) && playing == pass);
        printf("%u\n", (mask[0] | (unsigned)mask[1] << 8) & 0xfffu);
        if (pass == 3u) {
            mantra_tick(); /* the job for pass 4 waits: its result has the value before */
            assert(job_step);
            set_track(0, 1, SCRIPT, 2);
        }
        ui_ticks(4);
    }
    return 0;
}
