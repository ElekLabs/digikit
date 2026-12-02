/* core/sample-pool on the Digitakt II 1.17: the sample backing (dkrt_pool.h) borrows the stock sample pool. Finding 109 has every fact.
 *
 * A load takes a free stock slot from 0x3ff down to the device's floor and queues a job on the SampleLoaderBgWorker, as the stock
 * ReloadAllSamples does. The job opens the file with the stock path functions, builds the 16-byte key from the stored metadata and
 * calls the stock loader (never the assign wrapper: it writes the Elektron project). The stock loader deduplicates by key, so the same
 * file in two slots shares one block. A release is a job on the same worker, so it never overlaps a load. PCM never moves while a
 * handle is valid.
 *
 * Tasks: dkpool_load, dkpool_release, dkpool_check, dkpool_free_frames and dkpool_tick run in the runtime's UI-loop task. The jobs run
 * in the worker task and only write their own request and the stock tables through the stock loader; the results reach the runtime
 * from dkpool_tick, never from the worker. The emulator is single threaded: the loader's own locking on a real device is [open].
 *
 * A stock reset (ReloadAllSamples with 1, project or kit load) wipes our slots about 1.5 s later. dkpool_tick sees it as key word 0
 * becoming 0xffffffff, drops every handle and tells the runtime once (dkrt_pool_lost). The slot map is not used for that: it reads 0
 * after a reset. */

#include <stdint.h>
#include "dkrt_pool.h"
#include "cf/pool_core.h"
#include "cf/pool_events.h"
#include "cf/pool_peaks.h"
#include "dk_fw_samples.h"
#include "dk_fw_storage.h"

typedef uint32_t u32;
typedef int32_t i32;
typedef uint8_t u8;

extern const u32 sp_dev_slot_floor; /* device.s, from [adapter.sample_pool] slot_floor */
extern const u8
    sp_dsp_pool_base; /* anchor: its address is the pool origin in the DSP's view (0x8422b9c8) */

#define SP_REQS 16u
#define SP_PATH 256u

/* slot states */
#define SL_FREE 0u
#define SL_LOADING 1u /* reserved by a queued load */
#define SL_OWNED 2u
#define SL_RELEASE_WAIT 3u /* to be released, no request free yet */
#define SL_RELEASING 4u    /* a release job is queued */

/* request states */
#define RQ_FREE 0u
#define RQ_QUEUED 1u /* posted to the worker */
#define RQ_DONE 2u   /* the job finished; dkpool_tick delivers it */
#define RQ_LOAD 0u
#define RQ_RELEASE 1u

typedef struct Req {
    volatile u32 state;
    volatile i32 result;
    volatile u32 cancelled; /* dkpool_cancel: nobody waits for this load any more */
    u32 kind, slot, token, req;
    u32 pcm; /* PCM byte length from the file header (bytes 4..8), read before the stock loader runs */
    dkpool_handle *out;
    u8 path[SP_PATH];
} Req;

static Req reqs[SP_REQS];
/* The adapter borrows only the top 16 slots (device floor 0x3f0). */
static spp_peak peaks[SP_REQS][SPP_BINS];
static u8 peak_ready[SP_REQS];
static u8 peak_read[4096];
static u8 win_read[4096];       /* one read of dkpool_window_step */
static u8 slot_state[SP_SLOTS]; /* SL_* by stock slot */
static u8 slot_busy
    [SP_SLOTS]; /* nonzero for every slot this adapter holds (the argument of sp_pick_slot) */
static u32 slot_token[SP_SLOTS];
static u32
    tokens_issued; /* the token of a load is the count so far, from 1; the count never wraps */

/* The value of a 4-byte address literal that a generated site names (the site is one byte as far as the compiler knows). */
static u32 lit(const u8 *site)
{
    __asm__("" : "+r"(site));
    return *(const volatile u32 *)site;
}
static const u32 *keys(void)
{
    return (const u32 *)lit(&dk_fw_samples_slot_keys);
}
static const i32 *slot_map(void)
{
    return (const i32 *)lit(&dk_fw_samples_slot_map);
}
static const u8 *stereo_flags(void)
{
    return (const u8 *)lit(&dk_fw_samples_slot_stereo);
}
static const u32 *vector(void)
{
    return (const u32 *)lit(&dk_fw_samples_record_vector);
}

u32 dkpool_version(void)
{
    return DKPOOL_VERSION;
}

static void set_slot(u32 slot, u32 state)
{
    slot_state[slot] = (u8)state;
    slot_busy[slot] = state != SL_FREE;
}

/* Planes and frame count of the block the stock loader just made for `slot`. */
static i32 describe(u32 slot, const u32 *key, u32 pcm, dkpool_handle *out)
{
    const u32 *vec = vector();
    i32 idx = slot_map()[slot];
    u32 count = (u32)((vec[1] - vec[0]) / SP_REC_BYTES);
    const u32 *rec;
    if (idx < 0 || (u32)idx >= count)
        return DKPOOL_E_FORMAT;
    rec = (const u32 *)(vec[0] + (u32)idx * SP_REC_BYTES);
    return sp_geometry((u32)&sp_dsp_pool_base, rec[SP_REC_BLOCK / 4], rec[SP_REC_EXTENT / 4],
                       stereo_flags()[slot] != 0, pcm, key[2], out);
}

/* A sequential source scan on the same worker as the stock loader: 4 KiB
 * reads, bounded by the validated geometry, no UI-task PCM access. */
static i32 read_peaks(Req *r)
{
    u32 file[4], i, first = 0, frames = r->out->frames, ch = r->out->channels;
    spp_peak *p;
    if (r->slot < SP_SLOTS - SP_REQS || !frames || (ch != 1 && ch != 2))
        return DKPOOL_E_FORMAT;
    p = peaks[SP_SLOTS - 1u - r->slot];
    spp_clear(p);
    for (i = 0; i < 4; i++)
        ((volatile u32 *)file)[i] = 0;
    if (dk_fw_storage_path_open(r->path, (const u8 *)"r", file) != 0)
        return DKPOOL_E_READ;
    if (dk_fw_storage_path_read(peak_read, 64, file) != 64) {
        dk_fw_storage_path_close(file);
        return DKPOOL_E_READ;
    }
    while (first < frames) {
        u32 n = frames - first, bytes;
        if (r->cancelled)
            break;
        if (n > sizeof(peak_read) / (ch * 2u))
            n = sizeof(peak_read) / (ch * 2u);
        bytes = n * ch * 2u;
        if (dk_fw_storage_path_read(peak_read, bytes, file) != (i32)bytes)
            break;
        spp_feed(p, frames, first, peak_read, n, ch);
        first += n;
    }
    dk_fw_storage_path_close(file);
    return first == frames ? 0 : DKPOOL_E_READ;
}

/* The load job, in the worker task. */
static void run_load(Req *r)
{
    u32 handle[4], key[4], i;
    u8 head[12];
    i32 rc, got;
    if (r->cancelled) { /* still queued when the runtime gave up on it: do nothing, the slot stays free */
        r->result = DKPOOL_E_LOST;
        return;
    }
    for (
        i = 0; i < 4;
        i++) /* volatile: an initialiser would call memset, which a patched-in object cannot link */
        ((volatile u32 *)handle)[i] = ((volatile u32 *)key)[i] = 0;
    if (dk_fw_storage_path_open(r->path, (const u8 *)"r", handle) != 0) {
        r->result = DKPOOL_E_NOT_FOUND;
        return;
    }
    got = dk_fw_storage_path_read(
        head, 12,
        handle); /* the loader takes the key, not this handle, so the read cannot disturb it */
    rc = dk_fw_storage_directory_metadata(handle[0], key);
    dk_fw_storage_path_close(handle);
    if (got != 12 || rc != 0) {
        r->result = DKPOOL_E_READ;
        return;
    }
    rc = dk_fw_samples_loader_load(key, r->slot);
    if (rc == -1) {
        r->result = DKPOOL_E_POOL;
        return;
    }
    if (rc != 0) {
        r->result = DKPOOL_E_READ;
        return;
    }
    r->pcm = ((u32)head[4] << 24) | ((u32)head[5] << 16) | ((u32)head[6] << 8) | head[7];
    r->result = describe(r->slot, key, r->pcm, r->out);
    if (r->result == 0) {
        r->out->id = r->slot;
        r->out->token = r->token;
        /* Overview IO is optional: playback keeps the valid stock block even
           when the second source read fails. A new token gets one new attempt. */
        peak_ready[SP_SLOTS - 1u - r->slot] = read_peaks(r) == 0;
    } else {
        dk_fw_samples_slot_release(r->slot); /* a block we cannot describe is of no use */
    }
}

static void run_release(Req *r)
{
    dk_fw_samples_slot_release(r->slot);
    r->result = 0;
}

/* The runtime's job queue (dkrt_job_post): one step per request, in the worker task. */
static i32 step(u8 *ctx)
{
    Req *r = (Req *)ctx;
    if (r->kind == RQ_LOAD)
        run_load(r);
    else
        run_release(r);
    return 0;
}

/* In the UI task, once per job. */
static void done(u8 *ctx, i32 status)
{
    Req *r = (Req *)ctx;
    (void)status;
    __asm__ volatile("" ::: "memory");
    r->state = RQ_DONE;
}

static void post(Req *r)
{
    r->state = RQ_QUEUED;
    if (dkrt_job_post((uintptr_t)step, (uintptr_t)done, (u8 *)r) <=
        0) { /* no queue entry: finish the request at once, dkpool_tick delivers it */
        r->result = DKPOOL_E_READ;
        r->state = RQ_DONE;
    }
}

static Req *take_req(void)
{
    u32 i;
    for (i = 0; i < SP_REQS; i++)
        if (reqs[i].state == RQ_FREE)
            return &reqs[i];
    return 0;
}

i32 dkpool_load(u32 req, const dk_file_id *id, const u8 *path, dkpool_handle *out)
{
    Req *r;
    u32 slot, i;
    (void)id;
    if (!path || !out || tokens_issued == 0xffffffffu)
        return DKPOOL_E_CONTRACT;
    r = take_req();
    if (!r)
        return DKPOOL_E_CONTRACT;
    for (i = 0; i < SP_PATH && path[i]; i++)
        r->path[i] = path[i];
    if (i == SP_PATH)
        return DKPOOL_E_NOT_FOUND;
    r->path[i] = 0;
    slot = sp_pick_slot(sp_dev_slot_floor, keys(), slot_busy);
    if (!slot)
        return DKPOOL_E_POOL;
    set_slot(slot, SL_LOADING);
    slot_token[slot] = ++tokens_issued;
    r->kind = RQ_LOAD;
    r->slot = slot;
    r->token = slot_token[slot];
    r->out = out;
    r->req = req;
    r->result = 0;
    r->cancelled = 0;
    post(r);
    return DKPOOL_QUEUED;
}

/* Optional symbol (dkrt_pool.h): the runtime does not wait for load `req` any more. A job that has not started is dropped by the worker
 * when it gets to it (the stock queue cannot be edited); a job that runs finishes, and dkpool_tick releases its slot. The runtime
 * still gets one dkrt_pool_done for the request, with DKPOOL_E_LOST. */
void dkpool_cancel(u32 req)
{
    u32 i;
    for (i = 0; i < SP_REQS; i++)
        if (reqs[i].kind == RQ_LOAD && reqs[i].state == RQ_QUEUED && reqs[i].req == req)
            reqs[i].cancelled = 1;
}

static int current(const dkpool_handle *h)
{
    return h && h->id >= sp_dev_slot_floor && h->id < SP_SLOTS && slot_state[h->id] == SL_OWNED &&
           slot_token[h->id] == h->token;
}

static void queue_release(u32 slot)
{
    Req *r = take_req();
    if (!r) {
        set_slot(slot, SL_RELEASE_WAIT); /* dkpool_tick retries when a request is free */
        return;
    }
    set_slot(slot, SL_RELEASING);
    r->kind = RQ_RELEASE;
    r->slot = slot;
    r->out = 0;
    r->result = 0;
    post(r);
}

void dkpool_release(const dkpool_handle *h)
{
    if (current(
            h)) /* a stale handle (after a reset or a repeat) is ignored: its slot may belong to a newer load */
        queue_release(h->id);
}

i32 dkpool_check(const dkpool_handle *h)
{
    if (!current(h) || sp_slot_lost(keys(), h->id))
        return DKPOOL_E_LOST;
    return 0;
}

u32 dkpool_free_frames(void)
{
    const u32 *vec = vector();
    return sp_free_frames((const u32 *)vec[0], (const u32 *)vec[1]);
}

void dkpool_tick(void)
{
    u32 i, slot, lost = 0;
    /* 1. completions */
    for (i = 0; i < SP_REQS; i++) {
        Req *r = &reqs[i];
        if (r->state != RQ_DONE)
            continue;
        if (r->kind == RQ_RELEASE) {
            set_slot(r->slot, SL_FREE);
            r->state = RQ_FREE;
        } else {
            u32 req = r->req, release;
            u32 slot_of = r->slot;
            i32 result = sp_finish(r->result, r->cancelled, &release);
            set_slot(slot_of, r->result == 0 ? SL_OWNED : SL_FREE);
            r->state = RQ_FREE;
            if (release)
                queue_release(slot_of); /* loaded for nobody */
            sp_pool_done(req, result);
        }
    }
    /* 2. releases that waited for a request */
    for (slot = SP_SLOTS - 1u; slot >= sp_dev_slot_floor && slot < SP_SLOTS; slot--)
        if (slot_state[slot] == SL_RELEASE_WAIT)
            queue_release(slot);
    /* 3. a stock reset: key word 0 of an owned slot is -1 again */
    for (slot = SP_SLOTS - 1u; slot >= sp_dev_slot_floor && slot < SP_SLOTS; slot--)
        if (slot_state[slot] == SL_OWNED && sp_slot_lost(keys(), slot))
            lost = 1;
    if (lost) {
        for (slot = SP_SLOTS - 1u; slot >= sp_dev_slot_floor && slot < SP_SLOTS; slot--)
            if (slot_state[slot] == SL_OWNED)
                set_slot(slot, SL_FREE);
        sp_pool_lost();
    }
}

i32 dkpool_peaks(const dkpool_handle *h, u8 *out, u32 cap)
{
    if (dkpool_check(h) != 0 || h->id < SP_SLOTS - SP_REQS)
        return DKPOOL_E_LOST;
    if (!peak_ready[SP_SLOTS - 1u - h->id])
        return DKPOOL_E_READ;
    return spp_copy(peaks[SP_SLOTS - 1u - h->id], h->frames, out, cap);
}

/* Move the read position of an open path handle. Static finding (DT2 1.17 0x4015860a, not yet checked at run time): path.read reads
 * at word 1 of the 16-byte handle {id, pos, mode, open} and advances it, so writing a byte offset there is a seek. */
static void seek_to(u32 *handle, u32 offset)
{
    ((volatile u32 *)handle)[1] = offset;
}

/* One step of a peak window (dkrt_pool.h), in the worker task: opens the file by `path`, seeks to the PCM at frame *cursor and reads
 * at most DKPOOL_WINDOW_CHUNK bytes in 4 KiB reads. Each read is a whole number of frames, so no partial frame is carried. */
i32 dkpool_window_step(const dkpool_handle *h, const u8 *path, u32 first, u32 frames, u32 columns,
                       int16_t *out, u32 *cursor)
{
    u32 file[4], i, at, end, fb, per_read;
    if (dkpool_check(h) != 0)
        return DKPOOL_E_LOST;
    if (!path || !out || !cursor || !columns || !frames || (h->channels != 1 && h->channels != 2))
        return DKPOOL_E_CONTRACT;
    if (first > h->frames || frames > h->frames - first || *cursor < first ||
        *cursor > first + frames)
        return DKPOOL_E_CONTRACT;
    fb = h->channels * 2u;
    per_read = sizeof(win_read) / fb;
    at = *cursor;
    end = first + frames;
    if (end - at > DKPOOL_WINDOW_CHUNK / fb)
        end = at + DKPOOL_WINDOW_CHUNK / fb;
    for (i = 0; i < 4; i++)
        ((volatile u32 *)file)[i] = 0;
    if (dk_fw_storage_path_open(path, (const u8 *)"r", file) != 0)
        return DKPOOL_E_READ;
    seek_to(file, 64u + at * fb);
    while (at < end) {
        u32 n = end - at, bytes;
        if (n > per_read)
            n = per_read;
        bytes = n * fb;
        if (dk_fw_storage_path_read(win_read, bytes, file) != (i32)bytes) {
            dk_fw_storage_path_close(file);
            return DKPOOL_E_READ;
        }
        spp_window_feed(out, columns, first, frames, at, win_read, n, h->channels);
        at += n;
    }
    dk_fw_storage_path_close(file);
    *cursor = at;
    return at < first + frames ? 1 : 0;
}

/* Device-test addition: the overview of a stock slot's sample (SDK import dk_sample_stock_peaks; the page-2 waveform of a machine whose knob
 * D is the stock SAMP, docs/plans/xfade-stock-samp.md). The slot's key names the file (word 0 the file system id, word 1 its stored hash, word
 * 2 its bytes): a job on the runtime's worker reads the file through a read handle on that id (path.read checks only the open word, finding
 * 105) and folds it into 512 bins, as read_peaks does for a slot of ours. The last SS_VIEWS overviews are kept, each under its slot and key:
 * a new sample in the slot (another key) is read again. UI task only, but the job's step. */
#define SS_VIEWS 2u
#define SS_FREE 0u
#define SS_QUEUED 1u
#define SS_READY 2u
#define SS_FAILED 3u

typedef struct StockView {
    volatile u32 state;
    u32 slot, id, hash, bytes, channels;
    volatile u32 frames;
    volatile i32 result;
} StockView;

static StockView stock_views[SS_VIEWS];
static spp_peak stock_peaks[SS_VIEWS][SPP_BINS];
static u8 stock_read[4096];
static u32 stock_turn;

/* The job's step, in the worker task: the 64-byte header (bytes 4 .. 8: the PCM bytes), then the PCM in 4 KiB reads. */
static i32 stock_step(u8 *ctx)
{
    StockView *v = (StockView *)ctx;
    spp_peak *p = stock_peaks[v - stock_views];
    u32 file[4], pcm, frames, first = 0, ch = v->channels;
    ((volatile u32 *)file)[0] = v->id;
    ((volatile u32 *)file)[1] = 0;
    ((volatile u32 *)file)[2] = 0;
    ((volatile u32 *)file)[3] = 1;
    spp_clear(p);
    v->result = DKPOOL_E_READ;
    if (dk_fw_storage_path_read(stock_read, 64, file) != 64)
        return 0;
    pcm = ((u32)stock_read[4] << 24) | ((u32)stock_read[5] << 16) | ((u32)stock_read[6] << 8) |
          stock_read[7];
    if (!pcm || pcm % (2u * ch) || v->bytes < 64u || pcm > v->bytes - 64u) {
        v->result = DKPOOL_E_FORMAT;
        return 0;
    }
    frames = pcm / (2u * ch);
    while (first < frames) {
        u32 n = frames - first, bytes;
        if (n > sizeof(stock_read) / (ch * 2u))
            n = sizeof(stock_read) / (ch * 2u);
        bytes = n * ch * 2u;
        if (dk_fw_storage_path_read(stock_read, bytes, file) != (i32)bytes)
            return 0;
        spp_feed(p, frames, first, stock_read, n, ch);
        first += n;
    }
    v->frames = frames;
    v->result = 0;
    return 0;
}

static void stock_done(u8 *ctx, i32 status)
{
    StockView *v = (StockView *)ctx;
    __asm__ volatile("" ::: "memory");
    v->state = status == 0 && v->result == 0 ? SS_READY : SS_FAILED;
}

/* The overview of stock slot `slot` (1 .. 0x3ff): its bins into `out` (int16 min/max pairs, as dkpool_peaks) and its frames into `*frames`.
 * Returns the bin count when it is ready, 0 while the file is read (call again: from a page's draw), or a negative error (no sample in the
 * slot, a file that cannot be read). */
int32_t dk_sample_stock_peaks(u32 slot, u8 *out, u32 capacity, u32 *frames)
{
    const u32 *k;
    StockView *v = 0;
    u32 i;
    if (!slot || slot >= SP_SLOTS || !(slot & 0x7fu) || !out || !frames)
        return DKPOOL_E_CONTRACT;
    k = keys() + slot * SP_KEY_WORDS;
    if (k[0] == SP_KEY_FREE || k[0] == 0)
        return DKPOOL_E_NOT_FOUND;
    for (i = 0; i < SS_VIEWS; i++) {
        StockView *s = &stock_views[i];
        if (s->state == SS_FREE || s->slot != slot || s->id != k[0] || s->hash != k[1])
            continue;
        if (s->state == SS_QUEUED)
            return 0;
        if (s->state == SS_FAILED)
            return s->result ? s->result : DKPOOL_E_READ;
        *frames = s->frames;
        return spp_copy(stock_peaks[i], s->frames, out, capacity);
    }
    for (i = 0; i < SS_VIEWS && !v; i++) { /* a free view, else the older one that no job holds */
        StockView *s = &stock_views[(stock_turn + i) % SS_VIEWS];
        if (s->state != SS_QUEUED)
            v = s;
    }
    if (!v)
        return 0;
    stock_turn++;
    v->slot = slot;
    v->id = k[0];
    v->hash = k[1];
    v->bytes = k[2];
    v->channels = stereo_flags()[slot] ? 2u : 1u;
    v->frames = 0;
    v->state = SS_QUEUED;
    if (dkrt_job_post((uintptr_t)stock_step, (uintptr_t)stock_done, (u8 *)v) <= 0) {
        v->state = SS_FAILED;
        v->result = DKPOOL_E_READ;
    }
    return 0;
}

/* The table the samples service reads (src/cf/pool_events.h). */
const void *const sample_pool_info[11] = {
    (const void *)SP_INFO_MAGIC,      (const void *)DKPOOL_VERSION,     (const void *)0,
    (const void *)dkpool_load,        (const void *)dkpool_release,     (const void *)dkpool_check,
    (const void *)dkpool_free_frames, (const void *)dkpool_tick,        (const void *)dkpool_cancel,
    (const void *)dkpool_peaks,       (const void *)dkpool_window_step,
};

/* Device-test additions (runtime 0.13.7; a module that analyses the samples of the stock pool in a job, such as a machine's onset maps): the
 * identity of a slot's sample and a read of its PCM by that identity. */
int32_t dk_sample_stock_key(u32 slot, u32 *key)
{
    const u32 *k;
    if (!slot || slot >= SP_SLOTS || !(slot & 0x7fu) || !key)
        return DKPOOL_E_CONTRACT;
    k = keys() + slot * SP_KEY_WORDS;
    if (k[0] == SP_KEY_FREE || k[0] == 0)
        return DKPOOL_E_NOT_FOUND;
    key[0] = k[0];
    key[1] = k[1];
    key[2] = k[2];
    key[3] = stereo_flags()[slot] ? 2u : 1u;
    return 0;
}

/* In the caller's job step (the worker task, as stock_step): a read handle on the key's file-system id, the position set for each call. */
int32_t dk_sample_stock_read(const u32 *key, u32 first, u8 *buf, u32 frames, u32 *total)
{
    u32 file[4], fb, most, bytes;
    if (!key || !buf || (key[3] != 1u && key[3] != 2u) || key[2] < 64u)
        return DKPOOL_E_CONTRACT;
    fb = 2u * key[3];
    ((volatile u32 *)file)[0] = key[0];
    ((volatile u32 *)file)[1] = 0;
    ((volatile u32 *)file)[2] = 0;
    ((volatile u32 *)file)[3] = 1;
    most = (key[2] - 64u) / fb;
    if (total) {
        u8 head[64];
        u32 pcm;
        if (dk_fw_storage_path_read(head, 64, file) != 64)
            return DKPOOL_E_READ;
        pcm = ((u32)head[4] << 24) | ((u32)head[5] << 16) | ((u32)head[6] << 8) | head[7];
        if (!pcm || pcm % fb || pcm > key[2] - 64u)
            return DKPOOL_E_FORMAT;
        *total = pcm / fb;
        most = pcm / fb;
    }
    if (first >= most)
        return 0;
    if (frames > most - first)
        frames = most - first;
    bytes = frames * fb;
    seek_to(file, 64u + first * fb);
    if (dk_fw_storage_path_read(buf, bytes, file) != (i32)bytes)
        return DKPOOL_E_READ;
    return (int32_t)frames;
}
