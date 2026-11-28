#include "wave_job.h"
#include <dk/core/mem.h>
#include <dk/core/path.h>
#include <dk/core/text.h>
#include <dk/platform/io.h>
#include "table_view.h"
#include "wave.h"
#include "wt_gen.h"

#define HEADER 64u   /* the native sample file's header (docs/findings/14-plus-drive-format.md) */
#define PIECE 32768u /* bytes of a file write */
#define CHUNK 128u   /* samples of a peak window read (DK_SAMPLE_WINDOW_MAX) */
#define TICK_MS 5u

enum { BUILD, CREATE, WRITE, CLOSE };

typedef struct job {
    int active;
    unsigned kind, slot, frames;
    volatile unsigned done; /* frames built (I/O task) */
    volatile int
        have; /* CONVERT: the window of frame `done` is read (set by the UI task, cleared by the I/O task) */
    volatile unsigned phase;
    int32_t io, file;
    uint32_t size; /* bytes of the file */
    volatile uint32_t written;
    void *block;    /* the allocation */
    uint8_t *bytes; /* the file: header, then the table (16-byte aligned) */
    wt_work *work;
    wt_gen *gen;
    wt_conv *conv;
    int16_t *window;
    uint32_t src_token, src_frames;
    uint32_t win_first, win_count, win_step,
        win_got; /* the request being read (win_count 0: none) */
    char path[48];
} job;

static job g;

static void toast(const char *what, int32_t code)
{
    char text[DK_UI_TOAST + 1], number[12];
    uint32_t n = dk_text_append(text, sizeof text, 0, what);
    if (code) {
        dk_text_itoa(number, code);
        n = dk_text_append(text, sizeof text, n, " ");
        dk_text_append(text, sizeof text, n, number);
    }
    if (wave.ui)
        dk_ui_toast(wave.ui, text);
}

/* The settings key of a pool entry, as the SDK picker keeps the pool list (<dk/sample/picker.h>: "pool.0" .. "pool.15", the path bytes),
   so the entry is there again after the next load; no path removes the key. */
void wave_job_keep(unsigned slot, const char *path)
{
    char key[8] = "pool.", number[12];
    if (!wave.settings)
        return;
    dk_text_utoa(number, slot);
    dk_text_append(key, sizeof key, 5, number);
    if (path)
        (void)dk_settings_put(wave.settings, key, path, dk_text_len(path));
    else
        (void)dk_settings_remove(wave.settings, key);
}

static void read_tick(void *arg);

static void finish(void *arg, int32_t status)
{
    (void)arg;
    if (wave.ui)
        dk_ui_tick(wave.ui, read_tick, 0, 0);
    if (status == 0) {
        int32_t r = dk_sample_pool_set(wave.pool, g.slot, g.path);
        if (r < 0)
            toast("TABLE NOT LOADED", r);
        else
            wave_job_keep(g.slot, g.path);
    } else if (status == DK_IO_E_CANCELLED)
        toast("SAMPLE NOT READ", 0);
    else
        toast(status == DK_E_CONTRACT ? "NO +DRIVE WRITE" : "TABLE NOT SAVED",
              status == DK_E_CONTRACT ? 0 : status);
    dk_fw_free(g.block);
    g.block = 0;
    g.active = 0;
    table_view_hold(0);
}

/* The I/O task: one frame, or one piece of the file, per step. */
static int32_t step(void *arg)
{
    int32_t r;
    uint32_t n;
    (void)arg;
    /* an if chain: a switch compiles to a jump table in the code, which the pack's instruction check refuses */
    if (g.phase == BUILD) {
        if (g.kind == WAVE_JOB_GEN) {
            wt_gen_frame(g.gen, g.work, g.done);
            wt_store(g.work, (int16_t *)(void *)(g.bytes + HEADER), g.frames, g.done, 0);
        } else {
            if (!g.have)
                return DK_IO_WAIT;
            if (!wt_conv_feed(g.conv, g.work, g.window)) { /* PITCH: the second read of the frame */
                g.have = 0;
                return DK_IO_WAIT;
            }
            wt_store(g.work, (int16_t *)(void *)(g.bytes + HEADER), g.frames, g.done, g.conv->gain);
        }
        g.done = g.done + 1;
        if (g.done == g.frames)
            g.phase = CREATE;
        g.have = 0;
        return g.kind == WAVE_JOB_GEN || g.phase == CREATE ? DK_IO_MORE : DK_IO_WAIT;
    }
    if (g.phase == CREATE) {
        r = dk_files_create(wave.files, DK_FILES_SAMPLES, g.path, g.size, 0, DK_FILE_REPLACE);
        if (r == DK_E_BUSY)
            return DK_IO_MORE;
        if (r < 0)
            return r;
        g.file = r;
        g.phase = WRITE;
        return DK_IO_MORE;
    }
    if (g.phase == WRITE) {
        n = g.size - g.written < PIECE ? g.size - g.written : PIECE;
        r = dk_files_write(wave.files, g.file, g.written, g.bytes + g.written, n);
        if (r == DK_E_BUSY)
            return DK_IO_MORE;
        if (r < 0) {
            (void)dk_files_abort(wave.files, g.file);
            return r;
        }
        g.written = g.written + n;
        if (g.written == g.size)
            g.phase = CLOSE;
        return DK_IO_MORE;
    }
    r = dk_files_close(wave.files, g.file, 0);
    return r == DK_E_BUSY ? DK_IO_MORE : r;
}

/* The UI task, CONVERT: reads what the converter asks for (wt_conv_request), CHUNK values a call of the pool's peak window. A column
   holds min(0, v) and max(0, v) of its samples: for one sample their sum is the sample (a stereo sample gives a rough mix of both
   channels); for the four samples of a coarse read it follows their extremes. */
static void read_tick(void *arg)
{
    dk_sample_peak col[CHUNK];
    (void)arg;
    if (!g.active || g.phase != BUILD || g.have)
        return;
    if (!g.win_count) {
        wt_conv_request(g.conv, g.done, &g.win_first, &g.win_count, &g.win_step);
        g.win_got = 0;
    }
    while (g.win_got < g.win_count) {
        uint32_t at = g.win_first + g.win_got * g.win_step, n = g.win_count - g.win_got;
        if (n > CHUNK)
            n = CHUNK;
        if (at >= g.src_frames ||
            (g.src_frames - at) / g.win_step == 0) { /* past the sample's end */
            g.window[g.win_got++] = 0;
            continue;
        }
        if (n > (g.src_frames - at) / g.win_step)
            n = (g.src_frames - at) / g.win_step;
        int32_t got = dk_sample_pool_peaks_window(wave.pool, g.slot, g.src_token, at,
                                                  n * g.win_step, n, col, sizeof col);
        if (got == 0)
            return; /* being read: the next tick asks again */
        if (got != (int32_t)n) {
            /* the sample changed under the job, or cannot be read: the job ends without a file */
            (void)dk_io_cancel(g.io);
            return;
        }
        for (uint32_t i = 0; i < n; i++) {
            int32_t v = (int32_t)col[i].min + col[i].max;
            g.window[g.win_got + i] = (int16_t)(v > 32767 ? 32767 : v < -32768 ? -32768 : v);
        }
        g.win_got += n;
    }
    g.win_count = 0;
    g.have = 1;
    dk_io_wake(g.io);
}

/* The native sample header: mono, 48 kHz, the PCM's byte count (packages/dksample/src/native.rs). */
static void header(uint8_t *h, uint32_t pcm_bytes)
{
    for (unsigned i = 0; i < HEADER; i++)
        h[i] = 0;
    h[4] = (uint8_t)(pcm_bytes >> 24);
    h[5] = (uint8_t)(pcm_bytes >> 16);
    h[6] = (uint8_t)(pcm_bytes >> 8);
    h[7] = (uint8_t)pcm_bytes;
    h[10] = 0xbb; /* 48000 = 0x0000bb80 */
    h[11] = 0x80;
    h[0x14] = 0x7f;
}

/* "WAVE/GEN-1234-32", or "WAVE/<the sample's name, 10 characters>-P32" (F, P, S: the mode). */
static void name_table(const char *source)
{
    char number[12], leaf[11];
    uint32_t n = dk_text_append(g.path, sizeof g.path, 0, "WAVE/");
    if (g.kind == WAVE_JOB_GEN) {
        n = dk_text_append(g.path, sizeof g.path, n, "GEN-");
        dk_text_utoa(number, 10000u + wave_tool.seed);
        n = dk_text_append(g.path, sizeof g.path, n, number + 1);
        n = dk_text_append(g.path, sizeof g.path, n, "-");
    } else {
        static const char letter[WT_CONV_MODES][3] = {"-F", "-P", "-S"};
        dk_text_trunc(leaf, dk_path_leaf(source), sizeof leaf - 1);
        n = dk_text_append(g.path, sizeof g.path, n, leaf);
        n = dk_text_append(g.path, sizeof g.path, n, letter[wave_tool.mode % WT_CONV_MODES]);
    }
    dk_text_utoa(number, g.frames);
    dk_text_append(g.path, sizeof g.path, n, number);
}

int32_t wave_job_start(unsigned kind, unsigned slot)
{
    static char source[256];
    dk_sample_info info = {0, 0, 0, 0};
    uint32_t table_bytes, total;
    uint8_t *p;
    int mips;
    if (g.active || !wave.files || !wave.ui) {
        toast(g.active ? "TABLE JOB RUNNING" : "NO FILES", 0);
        return DK_E_BUSY;
    }
    g.kind = kind;
    g.slot = slot;
    g.frames = wave_tools_frames();
    source[0] = 0;
    if (kind == WAVE_JOB_CONVERT) {
        if (dk_sample_pool_status(wave.pool, slot) != DK_SAMPLE_READY ||
            dk_sample_pool_info(wave.pool, slot, &info) < 0 ||
            dk_sample_pool_path(wave.pool, slot, source, sizeof source) < 0) {
            toast("NO SAMPLE TO CONVERT", 0);
            return DK_E_NOT_FOUND;
        }
        /* A table with mips is read as its level 0, the standard table at its start. */
        g.src_frames = wt_shape(info.frames, &mips) && mips
                           ? info.frames / WAVE_MIP_FRAME * WAVE_FRAME
                           : info.frames;
        g.src_token = info.token;
    }
    table_bytes = WAVE_MAX_FRAMES * WAVE_MIP_FRAME * 2u;
    total = 16u + HEADER + table_bytes + sizeof(wt_work) + sizeof(wt_gen) + sizeof(wt_conv) +
            WT_CONV_BUFFER * 2u + 16u;
    g.block = dk_fw_alloc(total);
    if (!g.block) {
        toast("NO MEMORY FOR A TABLE", 0);
        return DK_E_NOMEM;
    }
    p = (uint8_t *)(((uintptr_t)g.block + 15u) & ~(uintptr_t)15u);
    g.bytes = p;
    p += HEADER + table_bytes;
    g.work = (wt_work *)(void *)p;
    p += sizeof(wt_work);
    g.gen = (wt_gen *)(void *)p;
    p += sizeof(wt_gen);
    g.conv = (wt_conv *)(void *)p;
    p += sizeof(wt_conv);
    g.window = (int16_t *)(void *)p;
    wt_init(g.work);
    if (kind == WAVE_JOB_GEN)
        wt_gen_begin(g.gen, wave_tool.seed, g.frames);
    else
        g.frames = wt_conv_begin(g.conv, wave_tool.mode, g.frames, 0, g.src_frames);
    if (!g.frames) {
        dk_fw_free(g.block);
        g.block = 0;
        toast("SAMPLE TOO SHORT", 0);
        return DK_E_NOT_FOUND;
    }
    name_table(source);
    g.size = HEADER + g.frames * WAVE_MIP_FRAME * 2u;
    header(g.bytes, g.size - HEADER);
    g.done = 0;
    g.have = 0;
    g.phase = BUILD;
    g.written = 0;
    g.win_count = 0;
    g.active = 1;
    table_view_hold(1);
    g.io = dk_io_post(step, finish, 0);
    if (g.io <= 0) {
        int32_t r = g.io ? g.io : DK_E_BUSY;
        g.active = 0;
        table_view_hold(0);
        dk_fw_free(g.block);
        g.block = 0;
        toast("TABLE JOB NOT STARTED", r);
        return r;
    }
    if (kind == WAVE_JOB_CONVERT)
        dk_ui_tick(wave.ui, read_tick, 0, TICK_MS);
    return 0;
}

int wave_job_progress(void)
{
    if (!g.active)
        return -1;
    /* the frames are 80 % of the bar, the file the rest */
    return (int)(g.done * 80u / g.frames +
                 (g.size ? (uint32_t)((uint64_t)g.written * 20u / g.size) : 0u));
}

void wave_job_fini(void)
{
    if (!g.active)
        return;
    /* shortcut: the unload cancels the step and the runtime gives no `done`, so the job's block (1.6 MiB of the firmware's heap) is not
       freed when the module is unloaded in the middle of a job; free it from a cancel hook when the SDK has one. */
    (void)dk_io_cancel(g.io);
    if (wave.ui)
        dk_ui_tick(wave.ui, read_tick, 0, 0);
    g.active = 0;
}
