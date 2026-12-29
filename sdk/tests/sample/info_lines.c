/* Checks the INFO lines of <dk/chooser/logic.h>: every status of a slot, mono and stereo, the longest path, a buffer that is too small, and a struct of the wrong size. */
#include <assert.h>
#include <dk/chooser/logic.h>
#include <dk/core/status.h>
#include <dk/sample/pool.h>
#include <signal.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

/* The lines of a slot, as the text of the page: each line ends with a '\n'. */
static void slot_text(const dk_sample_slot_info *s, char *out)
{
    uint32_t n = dk_sample_slot_info_count(s), i;
    char line[DK_SAMPLE_INFO_LINE];
    out[0] = 0;
    for (i = 0; i < n; i++) {
        dk_sample_slot_info_line(s, i, line, sizeof line);
        strcat(out, line);
        strcat(out, "\n");
    }
}

static dk_sample_slot_info slot(int32_t index, int32_t status, const char *path, uint32_t frames,
                                uint32_t rate, uint32_t channels)
{
    dk_sample_slot_info s = dk_sample_slot_info_init();
    s.index = index;
    s.status = status;
    s.path = path;
    s.frames = frames;
    s.rate = rate;
    s.channels = channels;
    return s;
}

static void slot_is(dk_sample_slot_info s, const char *want)
{
    char text[2048];
    slot_text(&s, text);
    assert(strcmp(text, want) == 0);
}

static void test_slot_lines_of_every_status(void)
{
    slot_is(slot(5, DK_SAMPLE_UNUSED, "A/B", 0, 0, 0), "SAMPLE 5\nEMPTY\n");
    slot_is(slot(2, DK_SAMPLE_QUEUED, "D/K.WAV", 0, 0, 0),
            "SAMPLE 2\nK.WAV\nD/K.WAV\nSTATE QUEUED\n");
    slot_is(slot(2, DK_SAMPLE_LOADING, "K.WAV", 0, 0, 0),
            "SAMPLE 2\nK.WAV\nK.WAV\nSTATE LOADING\n");
    slot_is(slot(2, DK_SAMPLE_QUEUED, NULL, 0, 0, 0), "SAMPLE 2\nSTATE QUEUED\n");
    slot_is(slot(2, DK_SAMPLE_QUEUED, "", 0, 0, 0), "SAMPLE 2\nSTATE QUEUED\n");
    slot_is(slot(3, DK_SAMPLE_READY, "DRUMS/KICKS/KICK808", 57600, 48000, 2),
            "SAMPLE 3\nKICK808\nDRUMS/KICKS/KICK808\nSTEREO 48000 HZ\n57600 FRAMES\nLENGTH 1.2s\n"
            "STATE READY\n");
    slot_is(slot(3, DK_SAMPLE_READY, "M", 48000, 48000, 1),
            "SAMPLE 3\nM\nM\nMONO 48000 HZ\n48000 FRAMES\nLENGTH 1.0s\nSTATE READY\n");
    /* a ready slot whose format could not be read has no format lines */
    slot_is(slot(3, DK_SAMPLE_READY, "M", 0, 0, 0), "SAMPLE 3\nM\nM\nSTATE READY\n");
    /* a status this runtime does not know shows its number */
    slot_is(slot(2, 7, NULL, 0, 0, 0), "SAMPLE 2\nSTATE 7\n");
    /* an error: the state line and the reason */
    slot_is(slot(4, DK_SAMPLE_E_FORMAT, "X/BAD", 0, 0, 0),
            "SAMPLE 4\nBAD\nX/BAD\nSTATE\nNEEDS PCM16 48K WAV\n");
    slot_is(slot(4, DK_SAMPLE_E_TOO_BIG, NULL, 0, 0, 0),
            "SAMPLE 4\nSTATE\nDOES NOT FIT THE POOL\n");
    slot_is(slot(4, -9999, NULL, 0, 0, 0), "SAMPLE 4\nSTATE\nERR -9999\n");
}

static void test_count_matches_the_lines(void)
{
    dk_sample_slot_info s = slot(3, DK_SAMPLE_READY, "A/B", 10, 48000, 2);
    char line[DK_SAMPLE_INFO_LINE];
    assert(dk_sample_slot_info_count(&s) == 7);
    /* a line past the count is empty */
    memset(line, 'x', sizeof line);
    dk_sample_slot_info_line(&s, 7, line, sizeof line);
    assert(line[0] == 0);
    dk_sample_slot_info_line(&s, 4000000000u, line, sizeof line);
    assert(line[0] == 0);
}

static void test_the_longest_path_shows_whole(void)
{
    char path[DK_CHOOSER_PATH], line[DK_SAMPLE_INFO_LINE];
    dk_sample_slot_info s;
    memset(path, 'D', 200);
    path[200] = '/';
    memset(path + 201, 'N', 54);
    path[255] = 0;
    s = slot(2, DK_SAMPLE_READY, path, 100, 48000, 1);
    dk_sample_slot_info_line(&s, 2, line, sizeof line);
    assert(strlen(line) == 255 && strcmp(line, path) == 0);
    dk_sample_slot_info_line(&s, 1, line, sizeof line);
    assert(strlen(line) == 54);
}

static void test_a_small_buffer_cuts_the_text_and_ends_it(void)
{
    dk_sample_slot_info s = slot(2, DK_SAMPLE_READY, "DRUMS/KICKS/KICK808", 57600, 48000, 2);
    char b[16];
    memset(b, 'x', sizeof b);
    dk_sample_slot_info_line(&s, 2, b, 6);
    assert(strcmp(b, "DRUMS") == 0 && b[6] == 'x');
    memset(b, 'x', sizeof b);
    dk_sample_slot_info_line(&s, 2, b, 1);
    assert(b[0] == 0 && b[1] == 'x');
    memset(b, 'x', sizeof b);
    dk_sample_slot_info_line(&s, 2, b, 0);
    assert(b[0] == 'x');
    dk_sample_slot_info_line(&s, 2, NULL, 4);
}

/* A struct that grew since the module was built is read as far as its size says; one that did not come from the constructor is refused loudly. */
static void test_the_size_of_the_struct(void)
{
    struct {
        dk_sample_slot_info info;
        uint32_t later;
    } grown;
    char text[512];
    pid_t child;
    int status = 0;
    grown.info = slot(1, DK_SAMPLE_QUEUED, NULL, 0, 0, 0);
    grown.info.size = sizeof grown;
    grown.later = 77;
    slot_text(&grown.info, text);
    assert(strcmp(text, "SAMPLE 1\nSTATE QUEUED\n") == 0);
    assert(dk_sample_slot_info_count(NULL) == 0);
    /* a refused pool state leaves an empty cell, not the caller's old bytes */
    {
        dk_chooser_cell cell;
        memset(&cell, 'x', sizeof cell);
        dk_sample_slot_cell(&cell, 1, 0, NULL);
        assert(!cell.left[0] && !cell.name[0] && !cell.right[0]);
    }

    child = fork();
    assert(child >= 0);
    if (child == 0) {
        dk_sample_slot_info bad = slot(1, DK_SAMPLE_QUEUED, NULL, 0, 0, 0);
        bad.size = DK_SAMPLE_SLOT_INFO_SIZE_V1 - 1;
        (void)dk_sample_slot_info_count(&bad);
        _exit(0);
    }
    assert(waitpid(child, &status, 0) == child);
    assert(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT);

    child = fork();
    assert(child >= 0);
    if (child == 0) {
        dk_sample_slot_state bad = dk_sample_slot_state_init();
        dk_chooser_cell cell;
        bad.size = DK_SAMPLE_SLOT_STATE_SIZE_V1 - 1;
        dk_sample_slot_cell(&cell, 1, 0, &bad);
        _exit(0);
    }
    assert(waitpid(child, &status, 0) == child);
    assert(WIFSIGNALED(status) && WTERMSIG(status) == SIGABRT);
}

static dk_chooser_row row(const char *name, uint32_t size)
{
    dk_chooser_row r;
    memset(&r, 0, sizeof r);
    strcpy(r.name, name);
    r.size = size;
    return r;
}

static void file_line_is(const dk_chooser_row *r, const char *dir, uint32_t i, const char *want)
{
    char line[DK_SAMPLE_INFO_LINE];
    dk_sample_file_info_line(r, dir, i, line, sizeof line);
    assert(strcmp(line, want) == 0);
}

static void test_file_lines(void)
{
    dk_chooser_row sized = row("K.WAV", 1234), unsized = row("K.WAV", 0);
    char dir[DK_CHOOSER_PATH], line[DK_SAMPLE_INFO_LINE];
    dk_chooser_row longest = row("N", 0);
    char b[8];
    assert(dk_sample_file_info_count(&sized) == 3);
    assert(dk_sample_file_info_count(&unsized) == 2);
    assert(dk_sample_file_info_count(NULL) == 0);
    file_line_is(&sized, "A/B", 0, "K.WAV");
    file_line_is(&sized, "A/B", 1, "A/B/K.WAV");
    file_line_is(&sized, "A/B", 2, "SIZE 1234 BYTES");
    file_line_is(&sized, "", 1, "K.WAV");
    file_line_is(&sized, NULL, 1, "K.WAV");
    file_line_is(&unsized, "A", 2, "");
    file_line_is(&sized, "A", 3, "");
    /* a folder and a name that make 255 bytes show whole; one byte more does not make a path */
    memset(dir, 'd', 253);
    dir[253] = 0;
    dk_sample_file_info_line(&longest, dir, 1, line, sizeof line);
    assert(strlen(line) == 255 && line[253] == '/' && line[254] == 'N');
    dir[253] = 'd';
    dir[254] = 0;
    dk_sample_file_info_line(&longest, dir, 1, line, sizeof line);
    assert(line[0] == 0);
    /* a small buffer cuts */
    memset(b, 'x', sizeof b);
    dk_sample_file_info_line(&sized, "A/B", 1, b, 5);
    assert(strcmp(b, "A/B/") == 0 && b[5] == 'x');
}

int main(void)
{
    test_slot_lines_of_every_status();
    test_count_matches_the_lines();
    test_the_longest_path_shows_whole();
    test_a_small_buffer_cuts_the_text_and_ends_it();
    test_the_size_of_the_struct();
    test_file_lines();
    return 0;
}
