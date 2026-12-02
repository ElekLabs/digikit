/* map.c: an onset map for every sample of the stock pool. UI task, but for the two steps marked.

   What happens, one small thing a step of xfade_map_tick (the module's tick, every 10 ms; a module's own tick, not a dk_ui_tick timer:
   the runtime knows the caller of an import only there, and dk_dsp_data_write and the jobs need it):
   - the keys of the slots are polled, 32 slots a pass (dk_sample_stock_key: the sample's file id, hash, bytes, channels). A slot whose
     key changed loses its map (the DSP's directory word is cleared) and wants a new one;
   - a slot that wants a map gets it from the cache (the bucket of the sample's hash, a file of the digikit store, read when first
     needed) or from a scan: a job on the loader's worker reads the sample's file 4 KiB a step (dk_sample_stock_read) through
     src/map_scan.c, SLICE steps a post, one post a pass, so the worker and the card are never held for long. First the slot a page
     shows, then the sample slots of the 16 tracks, then the pool in slot order;
   - a list is copied into the heap mirror and its directory word into the directory mirror; the writer sends what changed to the DSP
     (dk_dsp_data_write: heap words first, then directory words, 512 words a write), so a voice sees a directory word only after its
     list. A full heap is repacked once the lost room would fit the list (the directory is cleared, the heap sent again);
   - a bucket that changed is written back by an I/O job (the whole bucket, at most 16 KiB, replaced atomically), one bucket every
     2 s while a scan runs and all of them when nothing is left to scan.
   The cache is 64 buckets of at most 16 KiB (1 MiB): a bucket keeps its entries most recently used first and drops from the end when
   a new list does not fit. A bucket that does not read as one (cut, changed, another version) is empty: its samples are scanned again.
   Only "data/jrs/xfade/map-XX.bin" of DK_FILES_STORE is ever written.

   The log tells what happened (dk_log, level info): "xmap scan" slot << 16 | onsets, "xmap hit" the same from the cache, "xmap lost"
   slot, "xmap fail" slot, "xmap save" bucket << 16 | words, "xmap drop" entries dropped from a bucket, "xmap bad" bucket, "xmap done"
   the slots that have a map when nothing is left to do. */
#include "xfade.h"
#include "map.h"
#include "map_cache.h"
#include "map_scan.h"
#include <dk/platform/data.h>
#include <dk/platform/files.h>
#include <dk/platform/io.h>
#include <dk/platform/job.h>

#define SLOTS 1024u
#define HEAP 16384u /* XFADE_MAP_HEAP of src/dsp/xfade.s */
#define MAGIC 0x5a000000u
#define CHUNK 512u /* words of a dk_dsp_data_write */
#define BUCKETS 64u
#define BUCKET_WORDS 4096u
#define SLICE 8u        /* 4 KiB steps of one job post */
#define POLL 32u        /* slots polled a pass */
#define HITS 8u         /* cache hits taken a pass */
#define SAVE_AFTER 200u /* passes between two bucket writes while slots are scanned */
#define TICK_BLOCKS 15u /* 10 ms */
#define SAMP_WORD 28u   /* the Sound word of the stock sample slot */

enum { ST_NONE, ST_WANT, ST_MAPPED, ST_FAIL };
enum { B_NONE, B_CLEAN, B_DIRTY };

typedef struct Maps {
    uint32_t dir[SLOTS]; /* what the DSP's directory shall hold */
    uint32_t heap[HEAP]; /* and its heap: per list the frames covered, the count, the onsets */
    uint32_t zero[CHUNK];
    uint32_t sig[SLOTS]; /* the key last seen (0: none) */
    uint16_t off[SLOTS], len[SLOTS];
    uint8_t state[SLOTS];
    uint32_t top, lost, gen;
    /* the writer: dirty ranges of the mirrors; a write in flight */
    uint32_t hlo, hhi, dlo, dhi, clear, sent, sent_kind, sent_n, redo, on;
    int32_t werr;
    /* the scan job */
    xfade_scan scan;
    uint8_t pcm[4096];
    uint32_t key[4], slot, first, total, steps;
    volatile int32_t job, result, more;
    /* the cache */
    uint32_t *bucket[BUCKETS];
    uint8_t bstate[BUCKETS];
    uint32_t quiet;      /* passes since a bucket was last written */
    volatile int32_t io; /* 1 + the bucket an I/O job writes, 0: none */
    int32_t io_h, io_err;
    char path[48], io_path[48];
    uint32_t poll, next, hint, idle, last;
} Maps;

static Maps *m;
static dk_files *files;
static dk_dsp_link *link;

static uint32_t sig_of(const uint32_t *key)
{
    uint32_t s = key[0] * 0x9e3779b1u ^ key[1] * 0x85ebca6bu ^ key[2] * 0xc2b2ae35u ^ key[3];
    return s ? s : 1;
}

/* ---- the writer -------------------------------------------------------------------------------------------------------------- */

static void dirty_dir(uint32_t slot)
{
    if (m->dlo > m->dhi)
        m->dlo = m->dhi = slot;
    if (slot < m->dlo)
        m->dlo = slot;
    if (slot > m->dhi)
        m->dhi = slot;
    if (m->sent && m->sent_kind == 2)
        m->redo = 1; /* the write in flight may hold the old word */
}

/* One step of the writer. 1 when the DSP holds the mirrors. */
static int writer(void)
{
    int32_t r;
    uint32_t n;
    if (m->sent) {
        r = dk_dsp_data_busy();
        if (r == 1)
            return 0;
        m->sent = 0;
        if (m->redo)
            m->redo = 0;
        else if (r == 0) { /* in place: the range leaves the dirty set */
            if (m->sent_kind == 0) {
                if (--m->clear == 0 && !m->on) {
                    /* the directory is there: the voices may read it (the word belongs to the track: all 16 get it) */
                    m->on = 1;
                    for (uint32_t t = 0; t < 16; t++)
                        dk_dsp_link_page_word_set(link, t, XFADE_PW_MAPS, (int32_t)XFADE_MAPS_ON);
                }
            } else if (m->sent_kind == 1)
                m->hlo += m->sent_n;
            else
                m->dlo += m->sent_n;
        }
    }
    if (m->clear) { /* the whole directory to 0 first (the boot; a repack) */
        m->sent_kind = 0;
        m->sent_n = CHUNK;
        r = dk_dsp_data_write(4u * CHUNK * (2u - m->clear), m->zero, CHUNK);
    } else if (m->hlo < m->hhi) {
        n = m->hhi - m->hlo < CHUNK ? m->hhi - m->hlo : CHUNK;
        m->sent_kind = 1;
        m->sent_n = n;
        r = dk_dsp_data_write(4u * (SLOTS + m->hlo), m->heap + m->hlo, n);
    } else if (m->dlo <= m->dhi) {
        n = m->dhi + 1u - m->dlo < CHUNK ? m->dhi + 1u - m->dlo : CHUNK;
        m->sent_kind = 2;
        m->sent_n = n;
        r = dk_dsp_data_write(4u * m->dlo, m->dir + m->dlo, n);
    } else {
        return 1;
    }
    m->sent = r == 0;
    if (r != 0 && r != DK_E_BUSY && r != m->werr) { /* (told once a code) */
        m->werr = r;
        dk_log(1, "xmap werr", (uint32_t)r);
    }
    return 0;
}

/* ---- the lists ---------------------------------------------------------------------------------------------------------------- */

static void unpublish(uint32_t slot)
{
    if (m->len[slot]) {
        m->lost += m->len[slot];
        m->len[slot] = 0;
        m->dir[slot] = 0;
        dirty_dir(slot);
    }
}

/* All lists to the start of the heap, in slot order; the DSP gets an empty directory, the heap, then the directory. */
static int repack(void)
{
    uint32_t *old = dk_fw_alloc(4u * HEAP), top = 0;
    if (!old)
        return 0;
    for (uint32_t i = 0; i < m->top; i++)
        old[i] = m->heap[i];
    m->gen++;
    for (uint32_t s = 0; s < SLOTS; s++) {
        if (!m->len[s])
            continue;
        for (uint32_t i = 0; i < m->len[s]; i++)
            m->heap[top + i] = old[m->off[s] + i];
        m->off[s] = (uint16_t)top;
        m->dir[s] = MAGIC | (m->gen & 0x3ffu) << 14 | top;
        top += m->len[s];
    }
    dk_fw_free(old);
    m->top = top;
    m->lost = 0;
    m->clear = 2;
    m->redo = m->sent;
    m->hlo = 0;
    m->hhi = top;
    m->dlo = 0;
    m->dhi = SLOTS - 1u;
    return 1;
}

static void publish(uint32_t slot, uint32_t covered, uint32_t count, const uint32_t *onsets)
{
    uint32_t need = 2u + count, at;
    unpublish(slot);
    if (m->top + need > HEAP && (m->lost < need || !repack() || m->top + need > HEAP)) {
        m->state[slot] = ST_FAIL; /* no room: this slot keeps the detector */
        dk_log(1, "xmap full", slot);
        return;
    }
    at = m->top;
    m->heap[at] = covered;
    m->heap[at + 1] = count;
    for (uint32_t i = 0; i < count; i++)
        m->heap[at + 2 + i] = onsets[i];
    m->top += need;
    if (m->hlo >= m->hhi)
        m->hlo = at;
    m->hhi = m->top;
    m->gen++;
    m->off[slot] = (uint16_t)at;
    m->len[slot] = (uint16_t)need;
    m->dir[slot] = MAGIC | (m->gen & 0x3ffu) << 14 | at;
    dirty_dir(slot);
    m->state[slot] = ST_MAPPED;
}

/* ---- the cache ---------------------------------------------------------------------------------------------------------------- */

static const char *bucket_path(char *out, uint32_t b)
{
    char name[] = "map-00.bin";
    name[4] = "0123456789abcdef"[b >> 4];
    name[5] = "0123456789abcdef"[b & 15u];
    if (dk_data_path(out, sizeof(m->path), "jrs/xfade", name) < 0)
        out[0] = 0;
    return out;
}

/* The bucket of a sample, read from the store when first needed (a file that is no bucket is an empty one). 0: no memory. */
static uint32_t *bucket_of(uint32_t hash)
{
    uint32_t b = hash % BUCKETS, *w = m->bucket[b];
    int32_t r;
    if (w)
        return w;
    w = dk_fw_alloc(4u * BUCKET_WORDS + 16u);
    if (!w)
        return 0;
    w = (uint32_t *)(((uintptr_t)w + 15u) & ~(uintptr_t)15u);
    r = files ? dk_files_read(files, bucket_path(m->path, b), w, 4u * BUCKET_WORDS) : -1;
    if (r < 0 || !xfade_cache_valid(w, (uint32_t)r / 4u, BUCKET_WORDS)) {
        if (r >= 0)
            dk_log(1, "xmap bad", b);
        xfade_cache_reset(w);
    }
    m->bucket[b] = w;
    m->bstate[b] = B_CLEAN;
    return w;
}

static void touched(uint32_t hash)
{
    uint32_t b = hash % BUCKETS;
    if (xfade_cache_sum(m->bucket[b]) != m->bucket[b][3])
        m->bstate[b] = B_DIRTY;
}

/* The I/O task: one bucket to its file, replaced atomically. */
static int32_t save_step(void *arg)
{
    uint32_t b = (uint32_t)m->io - 1u, *w = m->bucket[b];
    int32_t r;
    (void)arg;
    if (m->io_h) { /* after an error with the session open */
        if (dk_files_abort(files, m->io_h) == DK_E_BUSY)
            return DK_IO_MORE;
        m->io_h = 0;
        return m->io_err;
    }
    r = dk_files_create(files, DK_FILES_STORE, m->io_path, 4u * w[2], 0, DK_FILE_REPLACE);
    if (r <= 0)
        return r < 0 ? r : -1;
    m->io_h = r;
    r = dk_files_write(files, m->io_h, 0, w, 4u * w[2]);
    if (r == 0) {
        r = dk_files_close(files, m->io_h, 0);
        if (r != DK_E_BUSY)
            m->io_h = 0;
    }
    if (!m->io_h)
        return r;
    m->io_err = r;
    return DK_IO_MORE;
}

static void save_done(void *arg, int32_t status)
{
    uint32_t b = (uint32_t)m->io - 1u;
    (void)arg;
    if (status == 0)
        dk_log(2, "xmap save", b << 16 | m->bucket[b][2]);
    else
        m->bstate[b] = B_DIRTY; /* later again */
    m->io = 0;
}

static void save_one(void)
{
    if (m->io || !files)
        return;
    for (uint32_t b = 0; b < BUCKETS; b++)
        if (m->bstate[b] == B_DIRTY) {
            xfade_cache_seal(m->bucket[b]);
            bucket_path(m->io_path, b);
            m->quiet = 0;
            m->bstate[b] = B_CLEAN;
            m->io = (int32_t)b + 1;
            if (dk_io_post(save_step, save_done, 0) <= 0) {
                m->bstate[b] = B_DIRTY;
                m->io = 0;
            }
            return;
        }
}

/* ---- the scan ----------------------------------------------------------------------------------------------------------------- */

/* The worker task: SLICE reads of 4 KiB through the scan. The one import a step may call is dk_sample_stock_read. */
static int32_t scan_step(void *arg)
{
    uint32_t frames = sizeof(m->pcm) / (2u * m->key[3]);
    int32_t n = dk_sample_stock_read(m->key, m->first, m->pcm, frames, m->first ? 0 : &m->total);
    (void)arg;
    if (n < 0)
        return n;
    m->more = 0;
    if (n == 0 || !xfade_scan_feed(&m->scan, m->pcm, (uint32_t)n, m->key[3]))
        return 0;
    m->first += (uint32_t)n;
    if (m->first >= m->total)
        return 0;
    m->more = 1;
    return ++m->steps % SLICE ? DK_JOB_MORE : 0;
}

static void scan_done(void *arg, int32_t status)
{
    (void)arg;
    m->result = status;
    m->job = status == 0 && m->more ? 2 : 3; /* 2: the next slice is due, 3: the scan ended */
}

static void scan_post(void)
{
    m->job = 1;
    if (dk_job_post(scan_step, scan_done, 0) <= 0)
        m->job = 2; /* the worker's table is full: next pass */
}

/* The scan of m->slot ended: its list to the DSP and the cache, when the slot still holds that sample. */
static void scan_end(void)
{
    uint32_t key[4], slot = m->slot, *w;
    int dropped;
    m->job = 0;
    if (dk_sample_stock_key(slot, key) != 0 || sig_of(key) != m->sig[slot])
        return; /* another sample by now: the poll made it want a map */
    if (m->result < 0) {
        m->state[slot] = ST_FAIL;
        dk_log(1, "xmap fail", slot);
        return;
    }
    xfade_scan_finish(&m->scan);
    publish(slot, m->scan.covered, m->scan.count, m->scan.out);
    dk_log(2, "xmap scan", slot << 16 | m->scan.count);
    w = bucket_of(key[1]);
    if (!w)
        return;
    dropped = xfade_cache_put(w, BUCKET_WORDS, key[1], key[2], m->scan.covered, m->scan.count,
                              m->scan.out);
    if (dropped > 0)
        dk_log(2, "xmap drop", (uint32_t)dropped);
    touched(key[1]);
}

/* A slot that wants a map: from the cache (1), or a scan starts (0). -1: not now (its bucket is being written, or no memory). */
static int start(uint32_t slot)
{
    uint32_t key[4], *w;
    const uint32_t *e;
    if (dk_sample_stock_key(slot, key) != 0 || sig_of(key) != m->sig[slot]) {
        m->state[slot] = ST_NONE; /* the poll looks at it again */
        m->sig[slot] = 0;
        return 1;
    }
    if (m->io == (int32_t)(key[1] % BUCKETS) + 1)
        return -1;
    w = bucket_of(key[1]);
    e = w ? xfade_cache_find(w, key[1], key[2]) : 0;
    if (e) {
        publish(slot, e[0], e[1], e + 2);
        touched(key[1]);
        dk_log(2, "xmap hit", slot << 16 | e[1]);
        return 1;
    }
    for (unsigned i = 0; i < 4; i++)
        m->key[i] = key[i];
    m->slot = slot;
    m->first = 0;
    m->total = 0;
    m->steps = 0;
    xfade_scan_init(&m->scan, XFADE_SCAN_CAP);
    scan_post();
    return 0;
}

/* The next slot that wants a map: the page's, a track's, then the pool in order. 0: none. */
static uint32_t pick(void)
{
    int32_t v;
    if (m->hint && m->state[m->hint] == ST_WANT)
        return m->hint;
    for (uint32_t t = 0; t < 16; t++)
        if (dk_debug_read_parameter(1, t, SAMP_WORD, &v) == 0 &&
            m->state[(uint32_t)v & 0x3ffu] == ST_WANT)
            return (uint32_t)v & 0x3ffu;
    for (uint32_t i = 0; i < SLOTS; i++) {
        uint32_t s = (m->next + i) % SLOTS;
        if (m->state[s] == ST_WANT) {
            m->next = s;
            return s;
        }
    }
    return 0;
}

static void poll_keys(void)
{
    uint32_t key[4];
    for (uint32_t i = 0; i < POLL; i++) {
        uint32_t s = m->poll, sig;
        m->poll = (m->poll + 1u) % SLOTS;
        sig = dk_sample_stock_key(s, key) == 0 ? sig_of(key) : 0;
        if (sig == m->sig[s])
            continue;
        if (m->len[s])
            dk_log(2, "xmap lost", s);
        unpublish(s);
        m->sig[s] = sig;
        m->state[s] = sig ? ST_WANT : ST_NONE;
        m->idle = 0;
    }
}

void xfade_map_tick(void)
{
    uint32_t slot, now;
    int settled, r;
    if (!m)
        return;
    now = dk_time_blocks(); /* one step every TICK_BLOCKS of the 1500 Hz block clock */
    if (now - m->last < TICK_BLOCKS)
        return;
    m->last = now;
    settled = writer();
    poll_keys();
    if (++m->quiet > SAVE_AFTER)
        save_one();
    if (m->job == 1)
        return;
    if (m->job == 2) {
        scan_post();
        return;
    }
    if (m->job == 3) {
        if (!m->io) /* (the I/O task may be reading the sample's bucket) */
            scan_end();
        return;
    }
    for (uint32_t i = 0; i < HITS; i++) {
        slot = pick();
        if (!slot)
            break;
        r = start(slot);
        if (r <= 0) {
            if (r < 0)
                break;
            return; /* a scan runs */
        }
    }
    if (pick() == 0)
        save_one();
    if (pick() == 0 && settled && !m->io && !m->idle) {
        uint32_t n = 0;
        for (uint32_t s = 0; s < SLOTS; s++)
            n += m->state[s] == ST_MAPPED;
        m->idle = 1;
        dk_log(2, "xmap done", n);
    }
}

void xfade_map_hint(unsigned slot)
{
    if (m && slot < SLOTS)
        m->hint = slot;
}

void xfade_map_open(dk_module_ctx *ctx)
{
    uint32_t key[4];
    uint8_t *p;
    /* the device-test imports (runtime 0.13.7): without them, or without memory, no maps: the stretch runs its detector */
    if (dk_sample_stock_key(1, key) == DK_E_MISSING || dk_dsp_data_busy() < 0)
        return;
    if (dk_dsp_link_open(ctx, &link) != DK_OK)
        return;
    p = dk_fw_alloc(sizeof(Maps));
    if (!p)
        return;
    for (uint32_t i = 0; i < sizeof(Maps); i++)
        p[i] = 0;
    if (dk_files_open(ctx, &files) != DK_OK)
        files = 0; /* no cache: every boot scans */
    m = (Maps *)p;
    m->clear =
        2; /* the DSP's directory is cleared before anything else (a module loaded again finds its old bss) */
    m->dlo = 1; /* (an empty range) */
}

void xfade_map_close(void)
{
    if (!m)
        return;
    /* (the runtime cancels the module's jobs before it frees its memory; the blocks of dk_fw_alloc stay with the firmware heap until
       the reboot: a job's last step may still read them) */
    m = 0;
}
