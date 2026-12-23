/* The on-device sample picker (docs/design/sample-picker.md): the chooser (sdk/src/chooser/chooser.c) filled with the 16 entries of a sampler
   machine's sample pool as a slot list, plus the pool's side panel (CLEAR, INFO) and the INFO page of an entry. The pure functions are in logic.c.
   Everything here runs in the UI task, so the statics need no lock. */
#include <dk/chooser/chooser.h>
#include <dk/platform/files.h>
#include <dk/platform/settings.h>
#include <dk/sample/picker.h>
#include <dk/sample/pool.h>
#include <dk/chooser/logic.h>
#include <dk/core/path.h>
#include <dk/core/text.h>

#define TRACKS DK_SAMPLE_POOL_ENTRIES

static dk_sample_pool *g_pool;
static dk_ui *g_ui;
static dk_settings
    *g_settings;        /* the module's settings: the pool list is kept in them; 0: not kept */
static int g_full_told; /* the SETTINGS FULL toast was shown and no put has succeeded since */
/* The loads of the picks that have not ended (the watch). Bit t is set from the pick of slot t until its load ends: READY or a clear end it silently, an error shows one message
   and ends it. g_need[t] is the size of the picked file, for the TOO BIG text; g_tries[t] counts the asks of the free run that the backing did not answer yet. The timer
   runs while a bit is set, whether the list is open or not. */
static uint32_t g_watch;
static uint32_t g_need[TRACKS];
static uint8_t g_tries[TRACKS];
static int g_watching;
static char g_path[DK_CHOOSER_PATH]; /* scratch: a pool path */
static dk_sample_picker_pick_fn *g_pick;
static void *g_pick_arg;

static void watch_tick(void *arg);
static void pool_cell(void *arg, int32_t t, int32_t is_current, dk_chooser_cell *out);
static int32_t pool_fill(void *arg, int32_t slot, const char *path, uint32_t size);
static void pool_error(void *arg, int32_t code, char *text);
static void pool_panel(void *arg, int32_t t, dk_chooser_panel *p);
static void pool_done(void *arg, int32_t slot);
static void info_cb(void *arg, int32_t t);
static int32_t pool_selectable(void *arg, int32_t slot);
static const char *pool_start(void *arg, int32_t slot);

/* The slots 0 to 15 as the SMP knob numbers them. */
static dk_chooser_desc pool_desc = {.title = "SAMPLES",
                                    .count = (int32_t)TRACKS,
                                    .cell = pool_cell,
                                    .root = DK_FILES_SAMPLES,
                                    .selectable = pool_selectable,
                                    .start = pool_start,
                                    .fill = pool_fill,
                                    .error_text = pool_error,
                                    .panel = pool_panel,
                                    .done = pool_done};

/* The settings key of pool entry t: "pool.0" to "pool.15" (a key holds no "/"). The value is the path without a terminating NUL. */
static void entry_key(char *key, uint32_t t)
{
    char num[12];
    dk_text_utoa(num, t);
    dk_text_cat(key, 8, "pool.", num);
}

/* Keeps the path of a set entry, or forgets the entry (path 0). A refused put (E_SET_FULL, E_SET_OFF) leaves an earlier value under the key, so
   the key is removed: the entry stays set for this session and is empty, not the old file, after the next load. A full record shows one toast
   until a put succeeds again. */
static void entry_keep(uint32_t t, const char *path)
{
    char key[8];
    int32_t rc;
    if (!g_settings)
        return;
    entry_key(key, t);
    if (!path) {
        (void)dk_settings_remove(g_settings, key);
        return;
    }
    rc = dk_settings_put(g_settings, key, path, dk_text_len(path));
    if (rc >= 0) {
        g_full_told = 0;
        return;
    }
    (void)dk_settings_remove(g_settings, key);
    if (rc == DK_E_SET_FULL && !g_full_told) {
        g_full_told = 1;
        (void)dk_ui_toast(g_ui, "SETTINGS FULL");
    }
}

/* The stored path of entry t into g_path: 1 when there is one. */
static int entry_stored(uint32_t t)
{
    char key[8];
    int32_t n;
    entry_key(key, t);
    n = dk_settings_get(g_settings, key, g_path, sizeof g_path - 1);
    if (n <= 0)
        return 0;
    g_path[n] = 0;
    return 1;
}

/* The pool list of the settings into the pool, in the order of docs/design/sample-api-1.5.md section 3: every stored entry is set at its index
   first, then the entries without a key are cleared (close, drain, unref). A live reload tears the module's pool down before init, so after a project
   change every sample is loaded again from the card. A hole stays a hole: an SMP value
   saved in a project still points at the same file. A file that is gone shows as the entry's error. */
static void restore_pool(void)
{
    uint32_t t;
    uint32_t stored = 0;
    for (t = 0; t < (uint32_t)pool_desc.count; t++)
        if (entry_stored(t)) {
            stored |= 1u << t;
            (void)dk_sample_pool_set(g_pool, t, g_path);
        }
    for (t = 0; t < (uint32_t)pool_desc.count; t++)
        if (!(stored & (1u << t)) && dk_sample_pool_status(g_pool, t) != DK_SAMPLE_UNUSED)
            (void)dk_sample_pool_clear(g_pool, t);
}

static const char *entry_path(int t)
{
    g_path[0] = 0;
    if (dk_sample_pool_path(g_pool, (uint32_t)t, g_path, sizeof g_path) < 0)
        g_path[0] = 0;
    return g_path;
}

/* ---- the watch of a pick ---- */

#define WATCH_MS 250
#define WATCH_TRIES 8 /* asks for the free run (2 s) before the message goes without it */

static void watch_stop_timer(void)
{
    if (g_watching)
        dk_ui_tick(g_ui, watch_tick, 0, 0);
    g_watching = 0;
}

/* The pick of `slot` (a file of `size` bytes) is loading: its end is watched from now on. A new pick of the slot is a new watch. */
static void watch_begin(uint32_t slot, uint32_t size)
{
    g_watch |= 1u << slot;
    g_need[slot] = size;
    g_tries[slot] = 0;
    if (!g_watching && dk_ui_tick(g_ui, watch_tick, 0, WATCH_MS) == 0)
        g_watching = 1;
}

/* The slot no longer needs its message (cleared or replaced by the user). */
static void watch_end(uint32_t slot)
{
    g_watch &= ~(1u << slot);
    if (!g_watch)
        watch_stop_timer();
}

/* One slot whose load has ended in the error `code`: the message "LOAD FAILED" and the reason. A pool that is too small names the free run; the backing may not have
   answered yet, so the message waits (returns 0) for the next tick up to WATCH_TRIES asks, then goes without it. Returns 1 when the message was shown. */
static int watch_report(uint32_t slot, int code)
{
    char text[DK_UI_TOAST];
    int32_t room = -1;
    if (code == DK_SAMPLE_E_TOO_BIG && g_need[slot]) {
        room = dk_sample_pool_free(g_pool);
        if (room == DK_SAMPLE_E_BUSY && ++g_tries[slot] < WATCH_TRIES)
            return 0;
    }
    dk_sample_pool_fail_text(text, code, g_need[slot], room);
    dk_ui_message(g_ui, "LOAD FAILED", text);
    return 1;
}

/* The UI tick while a pick is watched: reads the status of the picked slots only, the same status the row tail shows. */
static void watch_tick(void *arg)
{
    uint32_t t;
    (void)arg;
    for (t = 0; t < TRACKS; t++) {
        int32_t st;
        if (!(g_watch & (1u << t)))
            continue;
        st = dk_sample_pool_status(g_pool, t);
        if (st == DK_SAMPLE_QUEUED || st == DK_SAMPLE_LOADING)
            continue;
        if (st < 0 && !watch_report(t, st))
            continue;
        g_watch &= ~(1u << t);
    }
    if (!g_watch) {
        dk_ui_tick(g_ui, watch_tick, 0, 0);
        g_watching = 0;
    }
}

/* One entry as the screen shows it each frame: the number, the name and the tail for the state the pool is in now. */
static void pool_cell(void *arg, int32_t t, int32_t is_current, dk_chooser_cell *out)
{
    dk_sample_pool_state state;
    dk_sample_info info = {0, 0, 0, 0};
    (void)arg;
    state.status = dk_sample_pool_status(g_pool, (uint32_t)t);
    if (state.status == DK_SAMPLE_READY && dk_sample_pool_info(g_pool, (uint32_t)t, &info) < 0)
        info.frames = info.rate = info.channels = 0;
    state.name = state.status == DK_SAMPLE_UNUSED ? "" : dk_path_leaf(entry_path(t));
    state.frames = info.frames;
    state.rate = info.rate;
    state.channels = info.channels;
    dk_sample_pool_cell(out, t, is_current, &state);
}

/* YES on a file: the pool loads it into the slot (a filled slot is replaced). The result is the slot. */
static int32_t pool_fill(void *arg, int32_t slot, const char *path, uint32_t size)
{
    int32_t rc;
    (void)arg;
    rc = dk_sample_pool_set(g_pool, (uint32_t)slot, path);
    if (rc < 0)
        return rc;
    entry_keep((uint32_t)slot, path);
    watch_begin((uint32_t)slot, size);
    return slot;
}

/* YES on a slot that holds a sample (or is loading one) selects it. */
static int32_t pool_selectable(void *arg, int32_t slot)
{
    (void)arg;
    return dk_sample_pool_selectable(dk_sample_pool_status(g_pool, (uint32_t)slot));
}

/* The browser of a slot in use starts at its file; an empty slot has none. */
static const char *pool_start(void *arg, int32_t slot)
{
    (void)arg;
    if (!dk_sample_pool_replaceable(dk_sample_pool_status(g_pool, (uint32_t)slot)))
        return 0;
    return entry_path(slot);
}

static void pool_error(void *arg, int32_t code, char *text)
{
    char info[32];
    int i;
    (void)arg;
    dk_sample_pool_err_info(info, code);
    for (i = 0; info[i] && i < DK_UI_TOAST - 1; i++)
        text[i] = info[i];
    text[i] = 0;
}

/* The flow finished with a loaded slot: the machine sets its SMP value to it. */
static void pool_done(void *arg, int32_t slot)
{
    int32_t st;
    (void)arg;
    /* A slot that is still loading was selected, not filled: the flow ends, so its load is watched from here (a fill has begun its watch already, and keeps its file size). */
    st = dk_sample_pool_status(g_pool, (uint32_t)slot);
    if ((st == DK_SAMPLE_QUEUED || st == DK_SAMPLE_LOADING) && !(g_watch & (1u << slot)))
        watch_begin((uint32_t)slot, 0);
    if (g_pick)
        g_pick(g_pick_arg, slot);
}

static void clear_cb(void *arg, int32_t t)
{
    (void)arg;
    if (dk_sample_pool_clear(g_pool, (uint32_t)t) >= 0) {
        entry_keep((uint32_t)t, 0);
        watch_end((uint32_t)t);
    }
}

static void replace_cb(void *arg, int32_t t)
{
    (void)arg;
    dk_chooser_browse(t);
}

/* RIGHT on a slot: REPLACE (a slot in use: the browser for it), CLEAR (one press, no confirm) and INFO. */
static void pool_panel(void *arg, int32_t t, dk_chooser_panel *p)
{
    (void)arg;
    if (dk_sample_pool_replaceable(dk_sample_pool_status(g_pool, (uint32_t)t)))
        dk_chooser_panel_add(p, "REPLACE", replace_cb, 0, t);
    dk_chooser_panel_add(p, "CLEAR", clear_cb, 0, t);
    dk_chooser_panel_add(p, "INFO", info_cb, 0, t);
}

/* ---- the INFO page ---- */

/* The INFO lines of pool entry g_pool_info_at, pulled at every draw of the page: its number, name, path, format and state, one line each (the page wraps long ones by width). `line` builds
   the lines of the moment into statics when it is asked for line 0, as `count` is. */
static int32_t g_pool_info_at;
static char l_head[16], l_fmt[32], l_frames[32], l_len[24], l_state[16], l_err[32];
static const char *l_lines[9];
static uint32_t l_n;

static void info_build(void)
{
    char num[12], text[32];
    int32_t t = g_pool_info_at, st = dk_sample_pool_status(g_pool, (uint32_t)t);
    dk_sample_info info = {0, 0, 0, 0};
    l_n = 0;
    dk_text_utoa(num, (uint32_t)t);
    dk_text_cat(l_head, sizeof l_head, "SAMPLE ", num);
    l_lines[l_n++] = l_head;
    if (st == DK_SAMPLE_UNUSED) {
        l_lines[l_n++] = "EMPTY";
        return;
    }
    if (entry_path(t)[0]) {
        l_lines[l_n++] = dk_path_leaf(g_path);
        l_lines[l_n++] = g_path;
    }
    if (st == DK_SAMPLE_READY && dk_sample_pool_info(g_pool, (uint32_t)t, &info) >= 0) {
        dk_text_utoa(num, info.rate);
        dk_text_cat(l_fmt, sizeof l_fmt, info.channels == 2 ? "STEREO " : "MONO ", num);
        dk_text_cat(l_fmt, sizeof l_fmt, l_fmt, " HZ");
        l_lines[l_n++] = l_fmt;
        dk_text_utoa(num, info.frames);
        dk_text_cat(l_frames, sizeof l_frames, num, " FRAMES");
        l_lines[l_n++] = l_frames;
        dk_text_secs(text, info.frames, info.rate);
        dk_text_cat(l_len, sizeof l_len, "LENGTH ", text);
        l_lines[l_n++] = l_len;
    }
    if (st < 0) {
        dk_sample_pool_err_info(l_err, st);
        l_lines[l_n++] = "STATE";
        l_lines[l_n++] = l_err; /* the page wraps it by width */
    } else {
        dk_text_cat(l_state, sizeof l_state, "STATE ",
                    st == DK_SAMPLE_QUEUED    ? "QUEUED"
                    : st == DK_SAMPLE_LOADING ? "LOADING"
                                              : "READY");
        l_lines[l_n++] = l_state;
    }
}

static uint32_t info_count(void *arg)
{
    (void)arg;
    info_build();
    return l_n;
}

static const char *info_line(void *arg, uint32_t i)
{
    (void)arg;
    return i < l_n ? l_lines[i] : "";
}

static const dk_chooser_lines g_info = {sizeof(dk_chooser_lines), info_count, info_line, 0};

static void info_cb(void *arg, int32_t t)
{
    (void)arg;
    g_pool_info_at = t;
    dk_chooser_info(&g_info);
}

/* ---- the module's calls ---- */

int32_t dk_sample_picker_init(dk_sample_pool *pool, dk_files *files, dk_ui *ui,
                              dk_settings *settings)
{
    return dk_sample_picker_init_slots(pool, files, ui, settings, TRACKS);
}

int32_t dk_sample_picker_init_slots(dk_sample_pool *pool, dk_files *files, dk_ui *ui,
                                    dk_settings *settings, uint32_t slots)
{
    int32_t r;
    g_pool = 0;
    g_ui = 0;
    g_settings = 0;
    g_full_told = 0;
    g_watch = 0;
    g_watching = 0;
    if (slots < 1 || slots > TRACKS)
        return DK_E_RANGE;
    pool_desc.count = (int32_t)slots;
    if (!pool || !files || !ui)
        return DK_E_MISSING;
    r = dk_chooser_init(files, ui);
    if (r != DK_OK)
        return r;
    g_pool = pool;
    g_ui = ui;
    g_settings = settings;
    if (settings)
        restore_pool();
    return DK_OK;
}

void dk_sample_picker_open_pool(int32_t current, dk_sample_picker_pick_fn *pick, void *arg)
{
    if (!g_pool)
        return;
    g_pick = pick;
    g_pick_arg = arg;
    dk_chooser_open(&pool_desc, current);
}

void dk_sample_picker_fini(void)
{
    if (g_ui)
        watch_stop_timer();
    g_watch = 0;
    dk_chooser_fini();
    g_pool = 0;
    g_ui = 0;
    g_settings = 0;
    g_pick = 0;
}
