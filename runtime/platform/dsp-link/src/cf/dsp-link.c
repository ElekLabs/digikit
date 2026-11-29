/* core/dsp-link: the ColdFire end of the code channel (docs/findings/31-dsp-link.md).
 *
 * The block-frame sender (an interrupt handler, 1500 times a second) calls the driver with the frame: dl_frame_hook (tramp.s)
 * replaces that call, runs dl_tick and continues in the stock driver with the same arguments. The driver builds a PUSHR
 * queue of 4 bytes per frame halfword (a command halfword, then the data halfword) and starts the DMA at its end, from the
 * words the caller prepared. Only `len` bytes of the 0xabc are data; the data halves of the entries behind them are never
 * written by any stock code, and the DSP's receive DMA stores them in its ring (finding 23, S4b). dl_tick writes a chunk
 * into those halves before the driver runs, and reads the DSP's acknowledgement from the record copy the driver made
 * from the previous reply.
 *
 * A transfer is a run of chunks, each carrying its own destination (idx, off), checked by the DSP, which takes them in
 * order. The sender keeps up to WINDOW chunks in flight and goes back to the first one not taken when the acknowledgement
 * stalls. Format and the DSP side: src/dsp/dsp-link.inc.
 *
 * Interface for the runtime (C ABI, no struct results):
 *   int dl_send(u32 dst_l2, const void *buf, u32 len);   0 started; -1 busy; -2 bad destination or size
 *   int dl_send_win(u32 win, u32 dst_word, const void *buf, u32 len);   the same into window `win` (1: the voices registry, 2: the effect rows of core/fx, 3: the stats control words, only the runtime sends them),
 *       the destination in words from the start of the window; the DSP checks it against the window's size (status 3)
 *   int dl_poll(DlStatus *st);                           the state (DL_IDLE, DL_BUSY, DL_DONE, DL_ERROR), and *st filled
 *   int dl_diag(u32 *out, u32 n);                        the DSP's diagnostic words of the last block (layout: README.md and
 *       src/dsp/dsp-link.inc); returns the number of words written (at most n, at most DL_DG_WORDS), -1 when the image has no record
 *       address, -2 when the reply carries no diagnostic block (core/dsp-voice absent from the image, or the DSP halted
 *       before it ran: the heartbeat words of an earlier call stop moving, the block stays in the record copy)
 *   The one per-block callback of a module is set with dk_dsp_link_set_tick (below): `void cb(const volatile u16 *rec)` (NULL: off), called from dl_tick
 *       with the copy of the previous reply, in the block interrupt. It must be a short C function with no allocation and no logging. Off costs one pointer test.
 *   void dl_tick_cb_drop(u32 lo, u32 hi);   the runtime calls it after a module's fini: clears the callback when it points into [lo, hi)
 *   void dl_stats_hook(u32 (*cb)(u32 tag, u32 a, u32 b));   the runtime's feed of the DSP stats pages (P8d): dl_tick calls it for every reply whose
 *       acknowledgement slot holds a page of the stats window (tag magic DL_STATS_MAGIC, src/dsp/dsp-link.inc). Set by the runtime while the counters run and cleared when they stop or their owner is gone (with stats off the slot holds stock data); off costs one pointer test per block.
 *   Page words (dk_dsp_link_page_word_set, below; docs/plans/machine-page-words.md): 16 tracks x 8 words that dl_tick sends as chunks of their own
 *       (DL_PW_MAGIC) while no transfer runs; the DSP copies them into `_dk_page_word`. No acknowledgement: a changed track goes out DL_PW_REPEAT times,
 *       and every DL_PW_REFRESH blocks one track that was ever set goes out once more, so a chunk lost on the wire is repaired without a new set.
 * dst_l2 is a byte address in window 0 of the DSP: the reserved area (_dl_area; DL_AREA_BYTES - DL_SLOT_WORDS * 4 long) or the slot block of the hook stubs (DL_SLOT_WORDS words directly
 * below _dl_area, which a write may not leave), 4-aligned; len is a multiple of 4;
 * buf must stay valid until the state is DL_DONE or DL_ERROR. DL_DONE means the DSP has taken every chunk, has the bytes
 * in L2 and has invalidated its instruction caches. */

#include <stdint.h>

/* The opaque handle types of the service imports (sdk/sdk.toml [handle]); <dk/gen/imports.h> is not included: it also declares the old import names with the SDK's integer types. */
typedef struct dk_module_ctx dk_module_ctx;
typedef struct dk_dsp_link dk_dsp_link;

#include "dl-limits.h"

typedef unsigned int u32;
typedef unsigned short u16;
typedef unsigned char u8;

#define DL_MAGIC 0xD15Cu
#define DL_ACK_MAGIC 0xA5D1u
#define DL_ACK_OFF 0x60u
#define DL_DG_MAGIC 0xD1A6u /* low half of diagnostic word 0; the high half is the word count */
#define DL_DG_WORDS 32u
#define DL_STATS_MAGIC                                                                             \
    0x57A7u /* low half of the tag word of a stats page in the acknowledgement slot */
/* The largest area the 17-bit offset reaches (generated, sdk.toml); the DSP knows the real size (status 3). */
#define DL_AREA_BYTES DL_AREA_MAX_BYTES
/* DL_SLOT_WORDS (generated, sdk.toml [dsp.slots]): window 0 words 0 to DL_SLOT_WORDS - 1 are the slot block, the next word is the first word of the area. */
#define DL_WINDOW 12u
#define DL_STALL_FRAMES 900u /* 0.6 s without progress */
#define DL_END_FRAMES 6u

#define DL_IDLE 0u
#define DL_BUSY 1u
#define DL_DONE 2u
#define DL_ERROR 3u
#define DL_START 4u /* internal: dl_send has filled the request; the next tick starts it */

#define DL_E_RANGE 3u /* the DSP refused the destination (its status 3) */
#define DL_E_TIMEOUT 100u
#define DL_E_GEOMETRY 101u

typedef struct DlStatus {
    u32 state;
    u32 err;
    u32 nchunks; /* chunks of the transfer (known after the first tick) */
    u32 acked;   /* chunks the DSP has taken */
    u32 sent;    /* chunks written into frames, resends included */
    u32 resent;  /* times the sender went back */
    u32 nerr;    /* chunks the DSP dropped for a bad check */
} DlStatus;

/* The state of the sender. Offsets are read and written by tests (tools/patchkit/pk_dsplink.py): keep the order. */
typedef struct DlLink {
    volatile u32 state;
    u32 err;
    u32 buf;     /* address of the bytes */
    u32 dst_off; /* destination, words from the start of _dl_area */
    u32 nwords;
    u32 xid;
    u32 cap; /* payload words per chunk (from the frame geometry) */
    u32 nchunks;
    u32 acked;
    u32 next;
    u32 stall;
    u32 since;
    u32 sent;
    u32 resent;
    u32 nerr;
    u32 ending;
    u32 dirty;
    u32 win; /* the window of the transfer (appended: the order of the fields above is read by tests) */
    u32 pad
        [2]; /* 80 bytes: the state fills whole 16-byte cache lines, no code shares a line it writes to (flush check) */
} DlLink;

DlLink dl_link __attribute__((aligned(16)));

/* The per-block callback of a probe module (dk_dsp_link_set_tick); 0 = none. */
static void (*volatile dl_tick_cb)(const volatile u16 *rec);

/* The page words: the ColdFire's copy and what is left to send. A set marks its track; dl_tick sends one marked track a block (round robin), DL_PW_REPEAT
   times each, so a chunk the DSP drops for a bad check is covered without an acknowledgement. The refresh covers the rest (a frame the driver skips
   three times in a row, "SPI timing" in finding 31): every DL_PW_REFRESH blocks (0.17 s) the next track that was ever set is marked for one send, the
   whole table within 2.8 s. Nothing is sent, counted or tested beyond `pend` until a module sets a word. Read by tests (tests/test_dsplink.py): keep the order. */
#define DL_PW_MAGIC 0xD15Eu
#define DL_PW_TRACKS 16u
#define DL_PW_WORDS 8u
#define DL_PW_REPEAT 3u
#define DL_PW_REFRESH 256u /* a power of two */
typedef struct DlPageWords {
    volatile u32 word[DL_PW_TRACKS][DL_PW_WORDS];
    volatile u32 pend; /* bit t: track t has sends left */
    volatile u32 used; /* bit t: a word of track t was set (never cleared) */
    u32 next;          /* the track the round robin looks at first (interrupt only) */
    u32 beat;          /* blocks since the first set (interrupt only) */
    u32 fresh;         /* the track the refresh looks at first (interrupt only) */
    volatile u8 left[DL_PW_TRACKS];
} DlPageWords;

DlPageWords dl_pw;

/* The runtime's feed of the stats pages (dl_stats_hook); 0 = none. */
static u32 (*volatile dl_stats_cb)(u32 tag, u32 a, u32 b);

void dl_stats_hook(u32 (*cb)(u32, u32, u32))
{
    dl_stats_cb = cb;
}

void dl_tick_cb_drop(u32 lo, u32 hi)
{
    u32 a = (u32)dl_tick_cb;
    if (a >= lo && a < hi)
        dl_tick_cb = 0;
}

extern char _dl_area[]; /* the DSP object's reserved area (a DSP address) */
extern volatile u32
    dl_tx_lit; /* the literal of the driver's `lea tx_queue,a0`: the queue's address */
extern volatile u32
    dl_rec_lit; /* the literal of the handler's first `pea`: the address of the reply record copy (dl_diag) */

static u32 word_at(const u8 *p)
{
    return (u32)p[0] | ((u32)p[1] << 8) | ((u32)p[2] << 16) | ((u32)p[3] << 24);
}

static void put_half(u32 tx, u32 entry, u32 v)
{
    *(volatile u16 *)(tx + 4u * entry + 2u) = (u16)v;
}

/* word j of the tail, which starts at frame entry e0 */
static void put_word(u32 tx, u32 e0, u32 j, u32 v)
{
    put_half(tx, e0 + 2u * j, v & 0xffffu);
    put_half(tx, e0 + 2u * j + 1u, v >> 16);
}

int dl_send(u32 dst_l2, const void *buf, u32 len)
{
    u32 lo = (u32)_dl_area;
    DlLink *l = &dl_link;
    u32 st = l->state;
    if (st == DL_BUSY || st == DL_START || l->ending)
        return -1;
    /* window 0 is the slot block (DL_SLOT_WORDS words directly below _dl_area) and then the area; one transfer stays inside one of the two (the DSP refuses a chunk that
     * crosses word 16) */
    u32 slots = lo - 4u * DL_SLOT_WORDS;
    if ((dst_l2 & 3u) || (len & 3u) || len == 0u || dst_l2 < slots || buf == 0)
        return -2;
    if (dst_l2 < lo ? len > lo - dst_l2
                    : dst_l2 - lo >= DL_AREA_BYTES - 4u * DL_SLOT_WORDS ||
                          len > DL_AREA_BYTES - 4u * DL_SLOT_WORDS - (dst_l2 - lo))
        return -2;
    l->win = 0;
    l->buf = (u32)buf;
    l->dst_off = (dst_l2 - slots) >> 2;
    l->nwords = len >> 2;
    l->err = 0;
    l->acked = 0;
    l->nerr = 0;
    l->state = DL_START; /* last: the tick takes the request only now */
    return 0;
}

int dl_send_win(u32 win, u32 dst_word, const void *buf, u32 len)
{
    DlLink *l = &dl_link;
    u32 st = l->state;
    if (st == DL_BUSY || st == DL_START || l->ending)
        return -1;
    if (win == 0u || win > 3u || (len & 3u) || len == 0u || dst_word >= DL_AREA_MAX_WORDS ||
        buf == 0)
        return -2;
    l->win = win;
    l->buf = (u32)buf;
    l->dst_off = dst_word;
    l->nwords = len >> 2;
    l->err = 0;
    l->acked = 0;
    l->nerr = 0;
    l->state = DL_START;
    return 0;
}

int dl_poll(DlStatus *s)
{
    DlLink *l = &dl_link;
    u32 st = l->state;
    if (st == DL_START)
        st = DL_BUSY;
    s->state = st;
    s->err = l->err;
    s->nchunks = l->nchunks;
    s->acked = l->acked;
    s->sent = l->sent;
    s->resent = l->resent;
    s->nerr = l->nerr;
    return (int)st;
}

/* Record byte offset of diagnostic word j: slot row 1 + j / 2 (0x1c + 0x54 row), +0x44 for even j, +0x48 for odd j (words 14 and 15 are in row 8, 16 and 17 in row 9, 22 and 23 in row 12, 24 and 25 in row 13, 30 and 31 in row 16). */
static u32 diag_off(u32 j)
{
    return 0x1cu + 0x54u * (1u + j / 2u) + ((j & 1u) ? 0x48u : 0x44u);
}

int dl_diag(u32 *out, u32 n)
{
    const volatile u16 *rec = (const volatile u16 *)dl_rec_lit;
    u32 j, w0, count;
    if (!rec)
        return -1;
    w0 = (u32)rec[diag_off(0) / 2u] | ((u32)rec[diag_off(0) / 2u + 1u] << 16);
    if ((w0 & 0xffffu) != DL_DG_MAGIC)
        return -2;
    count = w0 >> 16;
    if (count > DL_DG_WORDS)
        count = DL_DG_WORDS;
    if (count > n)
        count = n;
    for (j = 0; j < count; j++) {
        u32 h = diag_off(j) / 2u;
        out[j] = (u32)rec[h] | ((u32)rec[h + 1u] << 16);
    }
    return (int)count;
}

static void finish(DlLink *l, u32 state, u32 err)
{
    l->err = err;
    l->state = state;
    l->ending = DL_END_FRAMES; /* END chunks tell the DSP to stop acknowledging */
}

static void write_chunk(DlLink *l, u32 tx, u32 e0, u32 idx, int end)
{
    u32 cap = l->cap;
    u32 first = idx * cap;
    u32 n = end ? 0u : l->nwords - first;
    u32 w0, w1, s1, s2, j;
    const u8 *p;
    if (n > cap)
        n = cap;
    w0 = DL_MAGIC | (idx << 16) | (l->win << 30);
    w1 = end ? (1u << 26)
             : ((l->dst_off + first) | (n << 17) | ((idx + 1u == l->nchunks) ? (1u << 25) : 0u));
    w1 |= l->xid << 27;
    s1 = w0 + w1;
    s2 = w0 + s1;
    put_word(tx, e0, 0, w0);
    put_word(tx, e0, 1, w1);
    p = (const u8 *)l->buf + 4u * first;
    for (j = 0; j < n; j++) {
        u32 w = word_at(p + 4u * j);
        s1 += w;
        s2 += s1;
        put_word(tx, e0, 2u + j, w);
    }
    put_word(tx, e0, 2u + n, s1 ^ s2);
}

/* One page-word chunk into the tail (words >= DL_PW_WORDS + 2): w0 = DL_PW_MAGIC | track << 16, the track's eight words, the check of write_chunk
   over all nine. Only called with a track pending. */
static void write_pw(u32 tx, u32 e0)
{
    DlPageWords *pw = &dl_pw;
    u32 pend = pw->pend, t = pw->next & (DL_PW_TRACKS - 1u), j, w0, s1, s2;
    while (!(pend & (1u << t)))
        t = (t + 1u) & (DL_PW_TRACKS - 1u);
    pw->next = t + 1u;
    w0 = DL_PW_MAGIC | (t << 16);
    s1 = w0;
    s2 = w0;
    put_word(tx, e0, 0, w0);
    for (j = 0; j < DL_PW_WORDS; j++) {
        u32 w = pw->word[t][j];
        s1 += w;
        s2 += s1;
        put_word(tx, e0, 1u + j, w);
    }
    put_word(tx, e0, 1u + DL_PW_WORDS, s1 ^ s2);
    if (pw->left[t] > 1u)
        pw->left[t]--;
    else {
        pw->left[t] = 0;
        pw->pend = pend & ~(1u << t);
    }
}

/* The refresh: mark the next used track for one send. Only called with a track used. A set that the interrupt cuts between its read and its write
   of `pend` may drop this mark; the next refresh sets it again. */
static void refresh_pw(void)
{
    DlPageWords *pw = &dl_pw;
    u32 used = pw->used, t = pw->fresh & (DL_PW_TRACKS - 1u);
    while (!(used & (1u << t)))
        t = (t + 1u) & (DL_PW_TRACKS - 1u);
    pw->fresh = t + 1u;
    if (!pw->left[t])
        pw->left[t] = 1;
    pw->pend |= 1u << t;
}

/* Called before the stock driver, with its arguments: len = data bytes, src = the data, reclen = frame bytes,
 * rec = the copy of the DSP's previous reply. Interrupt context. */
void dl_tick(int len, const u16 *src, int reclen, const volatile u16 *rec)
{
    DlLink *l = &dl_link;
    u32 st = l->state;
    u32 tx, e0, total, words;
    void (*cb)(const volatile u16 *) = dl_tick_cb;
    (void)src;
    if (cb)
        cb(rec);
    {
        u32 (*scb)(u32, u32, u32) = dl_stats_cb;
        if (scb && rec && rec[DL_ACK_OFF / 2u] == DL_STATS_MAGIC) {
            /* the slot holds a tag and two window words: three 32-bit words, the low half first (like the acknowledgement's) */
            const volatile u16 *p = rec + DL_ACK_OFF / 2u;
            scb((u32)p[0] | ((u32)p[1] << 16), (u32)p[2] | ((u32)p[3] << 16),
                (u32)p[4] | ((u32)p[5] << 16));
        }
    }
    if ((dl_pw.used & 0xffffu) && !(++dl_pw.beat & (DL_PW_REFRESH - 1u)))
        refresh_pw();
    if (st != DL_START && st != DL_BUSY && !l->ending && !l->dirty && !dl_pw.pend)
        return;
    tx = dl_tx_lit;
    e0 = ((u32)len / 2u + 1u) & ~1u;
    total = (u32)reclen / 2u;
    words = (total > e0 + 2u && total < 0x600u) ? (total - e0) / 2u : 0u;
    if (st == DL_START) {
        if (words < 4u) {
            l->cap = 0;
            finish(l, DL_ERROR, DL_E_GEOMETRY);
            return;
        }
        l->cap = words - 3u;
        l->nchunks = (l->nwords + l->cap - 1u) / l->cap;
        l->xid = (l->xid & 31u) + 1u;
        if (l->xid > 31u)
            l->xid = 1;
        l->next = 0;
        l->acked = 0;
        l->stall = 0;
        l->since = 0;
        l->sent = 0;
        l->resent = 0;
        st = l->state = DL_BUSY;
    }
    if (st == DL_BUSY) {
        u32 idx;
        if (rec && rec[DL_ACK_OFF / 2u] == DL_ACK_MAGIC) {
            u32 cum = rec[DL_ACK_OFF / 2u + 1u];
            u32 xs = rec[DL_ACK_OFF / 2u + 2u];
            if ((xs & 0xffu) == l->xid) {
                u32 status = xs >> 8;
                l->nerr = rec[DL_ACK_OFF / 2u + 3u];
                if (cum > l->acked && cum <= l->nchunks) {
                    l->acked = cum;
                    l->stall = 0;
                }
                if (status >= 2u) {
                    finish(l, DL_ERROR, status);
                    st = DL_ERROR;
                } else if (status == 1u && l->acked >= l->nchunks) {
                    finish(l, DL_DONE, 0);
                    st = DL_DONE;
                }
            }
        }
        if (st == DL_BUSY) {
            if (++l->stall > DL_STALL_FRAMES) {
                finish(l, DL_ERROR, DL_E_TIMEOUT);
            } else {
                l->since++;
                if (l->next > l->acked + DL_WINDOW ||
                    (l->next >= l->nchunks && (l->since % 24u) == 23u)) {
                    l->next = l->acked;
                    l->resent++;
                }
                idx = l->next < l->nchunks ? l->next : l->nchunks - 1u;
                if (l->next < l->nchunks)
                    l->next++;
                write_chunk(l, tx, e0, idx, 0);
                l->sent++;
                l->dirty = 1;
                return;
            }
        }
    }
    if (l->ending) {
        if (words >= 4u && l->cap) {
            write_chunk(l, tx, e0, 0, 1);
            l->dirty = 1;
        }
        l->ending--;
        return;
    }
    if ((dl_pw.pend & 0xffffu) && words >= DL_PW_WORDS + 2u) {
        write_pw(tx, e0); /* no transfer runs: one changed track's page words */
        l->dirty = 1;
        return;
    }
    if (l->dirty && words >= 1u) {
        put_word(tx, e0, 0, 0); /* no magic: the DSP sees stock frames again */
        l->dirty = 0;
    }
}

/* ---- the service imports of <dk/gen/imports.h> (docs/plans/sdk.md section 5.1) ---- */

static int dl_token; /* the dk_dsp_link handle: only a token */

int32_t dk_dsp_link_open(dk_module_ctx *ctx, dk_dsp_link **out)
{
    if (!ctx || !out)
        return -48; /* DK_E_CONTRACT */
    *out = (dk_dsp_link *)&dl_token;
    return 0;
}

int32_t dk_dsp_link_set_tick(dk_dsp_link *dl, uint8_t *cb)
{
    (void)dl;
    dl_tick_cb = (void (*)(const volatile u16 *))cb;
    return 0;
}

/* Fault table words 32 + t (the track words, src/dsp/dsp-link.inc): present only when word 48 holds the marker (DL_DG_MAGIC | 48 << 16;
   word 0 is not used: the DT2 machines dispatch rewrites it with the count 32). The block interrupt rewrites the record copy between any two
   reads, so the marker and the value are read twice and taken when both pairs agree. */
#define DL_TW_TRACKS 16u
#define DL_TW_COUNT 48u
#define DL_TW_MARK (DL_DG_MAGIC | DL_TW_COUNT << 16)

static u32 rec_word(const volatile u16 *rec, u32 j)
{
    u32 h = diag_off(j) / 2u;
    return (u32)rec[h] | ((u32)rec[h + 1u] << 16);
}

int32_t dk_dsp_link_track_word(dk_dsp_link *dl, uint32_t track, uint32_t *out)
{
    const volatile u16 *rec = (const volatile u16 *)dl_rec_lit;
    (void)dl;
    if (track >= DL_TW_TRACKS)
        return -46; /* DK_E_RANGE */
    if (!rec || !out)
        return -1; /* DK_E_NOT_FOUND */
    for (u32 i = 0; i < 4u; i++) {
        u32 a = rec_word(rec, DL_TW_COUNT), v = rec_word(rec, 32u + track),
            w = rec_word(rec, 32u + track), b = rec_word(rec, DL_TW_COUNT);
        if (a == DL_TW_MARK && b == DL_TW_MARK && v == w) {
            *out = v;
            return 0;
        }
    }
    return -1; /* DK_E_NOT_FOUND */
}

/* A page word (sdk/dsp/contract/dk_page_word.inc). Any context: the block interrupt may run between the stores. It then sends the new word with
   the old count, and the count set here sends it again, so the last value of a track always goes out DL_PW_REPEAT times. A value equal to the stored
   one sends nothing: both sides start at zero and the DSP's copy changes only through these chunks (the refresh repairs a lost one). */
int32_t dk_dsp_link_page_word_set(dk_dsp_link *dl, uint32_t track, uint32_t index, int32_t value)
{
    DlPageWords *pw = &dl_pw;
    (void)dl;
    if (track >= DL_PW_TRACKS || index >= DL_PW_WORDS)
        return -46; /* DK_E_RANGE */
    if (pw->word[track][index] != (u32)value) {
        pw->word[track][index] = (u32)value;
        pw->left[track] = DL_PW_REPEAT;
        pw->used |= 1u << track;
        pw->pend |= 1u << track;
    }
    return 0;
}
