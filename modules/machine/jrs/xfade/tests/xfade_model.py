"""float32 model of jrs/xfade's reader: digikit's SHOT machine's stereo PCM16 reader (tests/shot_model.py there) plus the REV.L and FWD.L crossfades.
It generates the reference tables of tests/rig/xfade.toml (rig_refs_gen.py); the checks run on the SHARC-only rig."""

import numpy as np
from support.sample_pool import pcm

FRAMES = 200
RATE_HZ = 48000
TOKEN = 7
REV, REV_L, FWD_L, FWD = (mode << 8 for mode in range(4))  # the PLAY word: mode * 256
STOCK_GAIN = np.uint32(0x3ECF1AA0).view(np.float32)  # DK_SAMPLE_STOCK_GAIN
THIRD = np.uint32(0x3EAAAAAB).view(np.float32)  # 1 / 3
LEFT, RIGHT = pcm(1), pcm(2)


def frames_of(word, frames=FRAMES):
    f = np.float32(np.float32(word) * np.float32(frames)) * np.float32(1 / 32512)
    return min(int(np.rint(f)), frames)


def xfade_of(word, start, end, reverse=False, frames=FRAMES):
    """Crossfade frames: round(XFD * L / 65024), at most the fade-in audio there is: the START frames before the region (FWD.L) or the
    frames - 1 - END after it (REV.L). Only for regions with that much audio outside (`loop`, `loop_rev`); the DSP's rule for less is
    `loop_moving`'s."""
    f = np.float32(np.float32(word) * np.float32(end - start)) * np.float32(1 / 65024)
    return max(0, min(int(np.rint(f)), frames - 1 - end if reverse else start))


def rate_of(note, src_rate=RATE_HZ):
    return round(src_rate / 48000 * 2 ** ((note - 60) / 12) * 65536)


def loop(plane, start, end, rate, blocks, xf=0):
    """A FWD.L voice over [start, end) at a constant Q16.16 rate: the reader's linear interpolation (a forward cursor at end - 1
    interpolates toward start), a wrap by the region length, and in the last `xf` frames before end the frames before start
    fading in: out = A + g (B - A), B at the cursor minus the region length, g = (index - (end - xf) + frac) / xf. Times the stock gain."""
    out = np.zeros(32 * blocks, dtype=np.float32)
    length = end - start
    zone = end - xf
    inv = np.float32(1) / np.float32(xf) if xf else np.float32(0)
    pos = start * 65536
    for n in range(32 * blocks):
        index, frac = divmod(pos, 65536)
        f = np.float32(frac / 65536)

        def at(i, j, f=f):
            a = np.float32(plane[i] / 32768)
            b = np.float32(plane[j] / 32768)
            return np.float32(a + np.float32(f * np.float32(b - a)))

        v = at(index, start if index + 1 >= end else index + 1)
        if xf and index >= zone:
            g = np.float32(np.float32(np.float32(index - zone) + f) * inv)
            p = index - length
            b = at(p, p + 1)
            v = np.float32(v + np.float32(np.float32(b - v) * g))
        out[n] = np.float32(v * STOCK_GAIN)
        pos += rate
        if pos >= end * 65536:
            pos -= length * 65536
    return out


def loop_rev(plane, start, end, rate, blocks, xf=0):
    """A REV.L voice over [start, end) from end - 1 at the Q16.16 rate `rate` (positive; the cursor runs down): the reader's interpolation
    toward index + 1 (end - 1 clamped), a wrap below start by the region length, and in the first `xf` frames of the region the frames from
    end on fading in: out = A + g (B - A), B at the cursor plus the region length, g = (index + frac - (start + xf)) * -(1 / xf). Times the
    stock gain."""
    out = np.zeros(32 * blocks, dtype=np.float32)
    length = end - start
    zone = start + xf
    k = -(np.float32(1) / np.float32(xf)) if xf else np.float32(0)
    pos = (end - 1) * 65536
    for n in range(32 * blocks):
        index, frac = divmod(pos, 65536)
        f = np.float32(frac / 65536)

        def at(i, j, f=f):
            a = np.float32(plane[i] / 32768)
            b = np.float32(plane[j] / 32768)
            return np.float32(a + np.float32(f * np.float32(b - a)))

        v = at(index, min(index + 1, end - 1))
        if xf and index < zone:
            g = np.float32(np.float32(np.float32(index - zone) + f) * k)
            q = index + length
            b = at(q, q + 1)
            v = np.float32(v + np.float32(np.float32(b - v) * g))
        out[n] = np.float32(v * STOCK_GAIN)
        pos -= rate
        if pos < start * 65536:
            pos += length * 65536
    return out


def loop_moving(plane, words, rate, reverse=False):
    """A FWD.L (REV.L with `reverse`) voice whose START, LEN and XFD words change from block to block (`words`: one (START, LEN, XFD) per
    block), as the DSP latches them. A loop cycle runs from one wrap to the next. At its first block (the note's first block, and the block
    after a wrap) the kernel range becomes [min(S, c), max(E, c + 1)) with S, E the live frames and c the cursor index, so the cursor
    carries on where it is (after a wrap, once the cursor is out of the old zone: a short loop at a high rate can wrap into it); X = round(XFD * (E - S) / 65024), at most the fade-in audio (S frames before the range forward, frames - 1 - E
    after it in reverse; where that is short, up to a third of the frames from the far end, taken from the range's head) and at most what
    keeps the zone clear of the cursor. The wrap target (START forward, END in reverse) is taken
    from the live S (E) in the first block that can reach the zone, clamped so that the cursor stays inside and the fade-in audio exists
    (X = 0 reads none: a REV.L loop to the sample's end keeps the last frame, as `loop_rev`).
    The end, X and the target hold until the wrap, so the zone always reads one region. The reader, wrap and crossfade are those of
    `loop` and `loop_rev`. Times the stock gain."""
    frames = len(plane)
    out = np.zeros(32 * len(words), dtype=np.float32)
    s0 = frames_of(words[0][0], frames)
    e0 = frames_of(words[0][0] + words[0][1], frames)
    pos = (e0 - 1 if reverse else s0) * 65536
    step = -rate if reverse else rate
    new_cycle, wrapped, target = True, False, False
    lo = hi = x = 0

    def at(i, j, f):
        a = np.float32(plane[i] / 32768)
        b = np.float32(plane[j] / 32768)
        return np.float32(a + np.float32(f * np.float32(b - a)))

    for k, (sw, lw, xw) in enumerate(words):
        c = pos >> 16
        s, e = frames_of(sw, frames), frames_of(sw + lw, frames)
        if wrapped and (c >= lo + x if reverse else c < hi - x):
            new_cycle = True
        if new_cycle:
            new_cycle, wrapped, target = False, False, False
            lo, hi = min(s, c), max(e, c + 1)
            f = np.float32(
                np.float32(np.float32(xw) * np.float32(e - s)) * np.float32(1 / 65024)
            )
            x = int(np.rint(f))
            # The fade-in audio: the frames outside the range, or, where there are fewer than X (STRT near 0 forward, the end near the
            # sample's end in reverse), the head of the range itself; the wrap target then moves in by X, so at most a third of the
            # frames up to the far end, which keeps the zone at most half the loop that plays.
            if reverse:
                third = int(np.rint(np.float32(np.float32(frames - 1 - lo) * THIRD)))
                room = min(max(frames - 1 - hi, third), c - lo)
            else:
                third = int(np.rint(np.float32(np.float32(hi) * THIRD)))
                room = min(max(lo, third), hi - c - 1)
            x = max(min(x, room), 0)
        if not target:
            reach = rate >> 11
            if reverse and c - reach - 1 < lo + x:
                hi, target = (
                    min(max(e, c + 1, lo + 2), frames - 1 - x if x else frames),
                    True,
                )
            elif not reverse and c + reach + 1 >= hi - x:
                lo, target = max(min(s, c, hi - 2), x), True
        length = hi - lo
        inv = np.float32(1) / np.float32(x) if x else np.float32(0)
        first = pos
        for n in range(32):
            index, frac = divmod(pos, 65536)
            f = np.float32(frac / 65536)
            if reverse:
                v = at(index, min(index + 1, hi - 1), f)
                zone = lo + x
                if x and index < zone:
                    g = np.float32(np.float32(np.float32(index - zone) + f) * -inv)
                    q = index + length
                    v = np.float32(v + np.float32(np.float32(at(q, q + 1, f) - v) * g))
            else:
                v = at(index, lo if index + 1 >= hi else index + 1, f)
                zone = hi - x
                if x and index >= zone:
                    g = np.float32(np.float32(np.float32(index - zone) + f) * inv)
                    p = index - length
                    v = np.float32(v + np.float32(np.float32(at(p, p + 1, f) - v) * g))
            out[32 * k + n] = np.float32(v * STOCK_GAIN)
            pos += step
            if not reverse and pos >= hi * 65536:
                pos -= length * 65536
            if reverse and pos < lo * 65536:
                pos += length * 65536
        wrapped = wrapped or pos != first + 32 * step
    return out


def max_step(x):
    """The largest sample-to-sample change of a signal."""
    return float(np.max(np.abs(np.diff(np.asarray(x, dtype=np.float64)))))


STOCK_STEP = np.uint32(0x3C55C8E7).view(np.float32)  # the end ramp step, G / 31
F32 = np.float32


def f32_bits(bits):
    return np.uint32(bits).view(np.float32)


# The raised cosine of a splice: 1/2 + y (b1 + y2 (b3 + y2 (b5 + y2 b7))), y = x - 1/2 (src/dsp/xfade.s)
B1, B3, B5, B7 = (f32_bits(b) for b in (0x3FC90FDB, 0xC0255DE7, 0x3FA335E3, 0xBE996966))


def dv_exp2(x):
    """core/dsp-voice's _dv_exp2 in float32: a degree-5 polynomial of 2^f on [0, 1) and the scale by 2^floor."""
    x = F32(F32(x) + F32(64))
    n = int(np.trunc(x))
    f = F32(x - F32(n))
    p = f32_bits(0x3AF61942)
    for c in (0x3C1347F4, 0x3D64AA27, 0x3E75EAD4, 0x3F31727B, 0x3F7FFFFF):
        p = F32(F32(p * f) + f32_bits(c))
    return F32(np.ldexp(p, n - 64))


def speed_rate(speed_unit, src_rate=RATE_HZ):
    """The grid rate (Q16.16) of SPEED unit 64 + v: srcrate * 65536 / 48000 * 2^(v / 32), as the DSP rounds it."""
    e = dv_exp2(F32(F32((speed_unit - 64) * 256) * F32(1 / 8192)))
    g = F32(F32(F32(src_rate) * f32_bits(0x3FAEC33E)) * e)
    return int(np.rint(g))


def sine_plane(frames, period, amp=16000):
    return np.rint(amp * np.sin(2 * np.pi * np.arange(frames) / period)).astype(
        np.int16
    )


# The time stretch (the XFADE_* defines of src/dsp/xfade.s).
DRIFT = 1024  # frames between the head and the grid that start a search
HOLD = 64  # blocks after an onset or a wrap without a drift splice (2048 samples)
GUARD = 512  # frames after an onset that no splice replays
TOL = 64  # a head within this of the grid when an onset's sync is due plays on
SYNC = 64  # samples of an onset's splice
HOP, HOPS, REFR, FLOOR, QMAX = 64, 4, 16, 2048, 4  # the detector
RING = 8  # hops of sums the detector keeps: the slow detector's window, the reverse detector's last four
RUN = 768  # samples before a reverse attack at which the head starts its run-in (a multiple of 256)
RSYNC = 256  # samples of that splice
SELFWAIT = 8  # blocks without a search for a head near the sync point after one that found the head itself
PRE = 48  # samples of a map onset's pre-roll: the head starts SYNC + PRE samples of its frames before it
MAPLEAD = 8192  # frames the map's feeder leads the further cursor by, on top of the detector's lead
CO_PTS, CO_GAP, CO_N, CO_OFF = 32, 16, 61, 496  # the coarse search
FI_PTS, FI_GAP, FI_R, FI_OFF = 32, 8, 8, 248  # the fine search
EBIAS = F32(
    1 << 22
)  # added to a segment's energy: quiet segments compare by the product alone
# A splice by the squared correlation of its two grains: (least rho^2, samples, 4 * the power lift at its middle).
CLASSES = (
    (f32_bits(0x3F4F5C29), 256, F32(0)),  # 0.81
    (f32_bits(0x3EB851EC), 512, f32_bits(0x3E8F5C29)),  # 0.36, 0.28
    (f32_bits(0x3DB851EC), 1024, f32_bits(0x3F428F5C)),  # 0.09, 0.76
    (F32(-1), 1024, f32_bits(0x3FB851EC)),  # 1.44
)
WRAP_LIFT = f32_bits(0x3F947AE1)  # 1.16: a loop's wrap
# The envelope gain (the XFADE_ENV build of src/dsp/xfade.s; `opts` env): a level window is the last EV_RING hops of EV_HOP frames
# behind a cursor, a hop the sum of |x| over EV_PTS points EV_GAP frames apart.
EV_HOP, EV_PTS, EV_GAP, EV_RING = 64, 8, 8, 24
EV_HOPS = 3  # hops a window follows its cursor by in a block
EV_FILL = 8  # hops a block of a starting splice's window
EV_JUMP = (
    512  # frames behind its cursor (or any before it) at which a window starts over
)
EV_NEAR, EV_FULL = (
    128,
    256,
)  # no gain for cursors within EV_NEAR frames, all of it from EV_FULL more
STOCK_GAIN_32 = f32_bits(0x3C4F1AA0)  # the stock gain / 32


def ev_recip(den):
    """1 / den as the DSP has it (den > 0): the mantissa m in [1, 2), y = 24/17 - 8/17 m, two Newton steps, times 2^-exponent."""
    bits = int(F32(den).view(np.uint32))
    m = f32_bits((bits & 0x007FFFFF) | 0x3F800000)
    y = F32(f32_bits(0x3FB4B4B5) - F32(m * f32_bits(0x3EF0F0F1)))
    for _ in range(2):
        y = F32(y * F32(F32(2) - F32(m * y)))
    return F32(y * f32_bits((254 - (bits >> 23)) << 23))


def wrap_samples(xfd):
    """The splice of a loop's wrap from the XFD word: 256 samples at 0, 512 below 64, else 1024."""
    return 256 if xfd < 256 else 512 if xfd < 64 << 8 else 1024


def stretch(
    plane,
    lo,
    hi,
    rh,
    rg,
    blocks,
    loop=False,
    first=None,
    xfd=0,
    splices=None,
    opts=None,
    plane_r=None,
    right=False,
):
    """The time stretch (SPEED not 0; README "Time stretch"): a grid cursor g at rate `rg` is the time, a read head h at rate `rh` (Q16.16,
    signed) plays; a splice fades a new head t in over L samples with the raised cosine while h fades out, then h = t.
    Each block, in this order:
    - No splice running: the sync point is the first onset of the queue before the region's bound, else the bound. An onset whose
      distance from the grid is at most SYNC + 32 samples of grid frames is taken: t starts as many samples of head frames before
      it as the grid is from it (whole frames, SYNC samples at least), L = SYNC
      (a head within TOL frames of the grid, or past the onset, plays on instead); it is the last onset P and HOLD starts. In reverse
      the queue holds attacks, and the sync point is RUN samples before one (of grid frames for the grid, of head frames for the
      head): t starts there over RSYNC samples and runs in to the attack (not from above the attack before; no search meanwhile). A loop's bound
      does the same with L = `wrap_samples(xfd)` to its entry, once per wrap whatever `rg` (a rate for each block: SPEED turned) does
      meanwhile (a grid that slowed under the splice wraps when the head is at the entry; a wrap that is late for its splice, or that
      the grid passed under another splice, takes L = SYNC as soon as it can), and restarts the detector there (a sample with no
      audio before the entry: t starts at the entry in the block of the wrap, at full level, while h fades out). Three blocks
      before that, a loop whose entry is no attack against its end (`percussive`, looked at once a wrap, a block earlier, in a
      block that decides nothing else) starts a search around the grid one loop
      back instead: its splice (at least that L) joins the loop's end to its start in phase. Else a search runs over three blocks: started by a head more than DRIFT frames off
      the grid (not while HOLD runs), a head within reach of the sync point, or a head out of the region; the coarse block picks
      the best of CO_N starts 16 frames apart around the grid, inside the window [P + GUARD, sync point - 128 - 576 samples of head
      frames] (the end of a one-shot: - 1 - 288 samples), by the normalised correlation of CO_PTS points 16 frames
      apart with the head's next segment; the fine block the best of 17 starts a frame apart around it (FI_PTS points 8 apart)
      and the class of the splice (CLASSES) from its correlation; the third block starts the splice, shortened so that it ends
      before the sync point's own splice starts, the old head fades out before the sync point and the new one has room there.
      A search that found the head itself (within a frame) starts none, and the head near the sync point no search for SELFWAIT blocks.
      The searches read the mean of the two planes.
    - The detector (not in a search's two blocks or between a wrap's splice and the wrap; under a wrap's splice it runs again once
      the grid has wrapped): up to HOPS hops of HOP frames from `scan`, until
      it leads the further cursor by 2560 samples of the faster rate. A hop's sums of |x[p + 4] - x[p]| and |x[p]| over 16 points
      4 frames apart, each added to the hop before's, are an onset when either is more than FLOOR above 4 times its envelope of
      the hop before (the envelope: the largest sum, falling 1/16 a hop), REFR hops after the last one, the note's start, a wrap
      or the detector's restart at the earliest: at the hop's start, or a hop before it when the hop before's own sums were
      already FLOOR above the envelopes (the attack began there); forward, then at the first point of those hops that is above
      one point's share of the bound (`refine`). An onset drops a search. The sums are the mean of the two
      planes' (`plane_r`; one plane: its own). Forward, the slow detector beside it: the last RING hops' own sums against 1.5
      times their envelope of RING to 2 RING hops before, at the first of them that is as loud by itself. In reverse, instead of
      both: two hops against 4 times the two below them; a one-shot that ends loud ends on an attack.
    - 32 samples: out = h + w (t - h), times 1 + lift (1 - w) w (the wrap at full level: h - w h + t); the grid ends a one-shot
      (the block ramps down) and wraps in a loop.
    Read cursors are clamped to [lo, hi - 1] in a one-shot and to the sample in a loop. Times the stock gain. `splices` collects
    (sample, kind, the head's index, t's index, L) of each splice start and (sample, "onset" or "slow", index) of each onset.
    `right` returns the right output (the same cursors on `plane_r`).
    `opts` env (the XFADE_ENV build; off: the main build): the head's level follows the grid's, so a tail fades over the stretched
    time. Forward only (in reverse the gain is 1). Each block that is not a search's, before its samples: the head, the grid and a
    splice's t each keep a level window (EV_*: it follows its cursor by whole hops, starts over when the cursor jumps, and from
    the hop that holds the last onset P); a splice that ended gives t's window to the head; a splice that starts fills t's window
    with the hops behind t, back to P at most, the oldest first, EV_FILL a block (it follows t after that). Level = the window's mean + 32 a point. Target = grid level / head level (the
    head's fading to t's with the splice's samples), within 1/4 .. 4, 1 inside 0.89 .. 1.12, scaled by the cursors' distance
    (EV_NEAR, EV_FULL), and one-sided: a head ahead of the grid is only lifted, one behind only lowered. 1 during a wrap (WSYNC),
    an onset's splice or with an empty window. The gain moves half way to the target a block (to 1 at once in the block a sync
    point is taken: P moved), as a ramp in the block's gain ramp.
    `opts` map (tests/xfade_map.py: the sorted onset frames of the sample; `covered`: the frames the list covers, default all;
    `map_from`: the block from which the voice sees it, default 0): while the head and the grid are before `covered` the
    onsets come from the map and the detector does not run (a change of that starts the queue over from the cursors, as a
    cursor's jump does). Each block the feeder queues the map's onsets from `scan` to the further cursor's lead + MAPLEAD frames
    while the queue has room, in the order of play (also in a search's blocks). With the map:
    - a forward onset is taken when the grid is SYNC + PRE + 16 samples before it, and t starts SYNC + PRE samples of head frames
      before it: the attack is on the grid whatever the hop the detector would have found it in;
    - a head that reaches the next onset's sync point long before the grid waits there (forward: within 192 samples of the onset
      with the grid more than 256 samples from it; reverse: within 64 samples of the run-in's start with the grid more than 128
      samples from its turn): the output fades out over 64 samples (the block's gain ramp), the head is held 128 samples of its
      frames before the onset (reverse: at the run-in's start), and when the onset is due it starts from the sync point with no
      splice while the output fades in over 64 samples (an onset due before the fade-out ended takes its splice as ever). A
      close pair (a flam, a kick on a hat) keeps its second hit on the grid; the first hit's tail is cut instead. Not in the
      XFADE_ENV build;
    - a head that is past the next onset all the same makes it the last onset (no replay);
    - a search with no room between the last onset's guard and the next one does not start (SELFWAIT blocks);
    - a forward loop's entry is an attack when the map has an onset within 96 frames of it."""
    o = dict(
        onsets=True,
        classes=CLASSES,
        slow=True,
        rev=True,
        noself=True,
        env=False,
        map=None,
        covered=None,
        map_from=0,
    )
    o.update(opts or {})
    frames = len(plane)
    x = np.asarray(plane).astype(np.int64)
    xr = x if plane_r is None else np.asarray(plane_r).astype(np.int64)
    xo = (xr if right else x).astype(np.float32)  # the plane this output reads
    xf = ((x + xr).astype(np.float32) * F32(0.5)).astype(
        np.float32
    )  # the searches read the mean of the planes
    out = np.zeros(32 * blocks, dtype=np.float32)
    d = -1 if rh < 0 else 1
    rgs = (
        None if isinstance(rg, int) else rg
    )  # a grid rate for each block (SPEED turned while the note plays)
    if rgs is not None:
        rg = rgs[0]
    arh, arg = abs(rh), abs(rg)
    wrap = hi - lo if loop else 0
    clo, chi = (0, frames - 1) if loop else (lo, hi - 1)
    if first is None:
        first = hi - 1 if d < 0 else lo
    entry = hi - 1 if d < 0 else lo  # where a loop's grid enters
    bound = lo - 1 if d < 0 else hi  # the first index past the region
    h = g = first << 16
    t, n, L, inv, lift, add = 0, 0, 0, F32(0), F32(0), False
    scan, valid, refr, queue = first, 0, REFR, []
    env = enva = envp = envap = eprev = aprev = 0
    ring, hc, s8e, s8a, sde, sda, se0, sa0, se1, sa1 = [], 0, 0, 0, 0, 0, 0, 0, 0, 0
    endmark, swait, perc = False, 0, 0
    rev = o["rev"] and d < 0
    P, hold, stage, wsync = first, HOLD, 0, 0
    CB = cmin = cmax = TS = cls = hp0 = wmode = 0
    lw = wrap_samples(xfd)
    lwsh = 17 - lw.bit_length()  # arh >> lwsh: lw samples of head frames
    ending = None
    # the map: the onsets, the frames they cover; the voice's mode (the map's onsets, else the detector's); the wait at a sync
    # point (parked) and the output's level at the block's end and start
    mp = None if o["map"] is None else [int(v) for v in o["map"]]
    covered = frames if o["covered"] is None else o["covered"]
    mapped, parked, dg, dg0, restart = False, False, F32(1), F32(1), False
    # the envelope gain: the windows [next hop, hops, sum, ring] of the head, the grid and t; the gain - 1 at the block's end and
    # start; the P the windows last saw; a splice ended
    ev = {c: [0, 0, 0, [0] * EV_RING] for c in "hgt"}
    egx = egx0 = F32(0)
    evp, moved, fill = 0, False, 0

    def ev_hop(c, base):
        at = base + EV_GAP * np.arange(EV_PTS)
        a = (int(np.sum(np.abs(x[at]))) + int(np.sum(np.abs(xr[at])))) >> 1
        w = ev[c]
        slot = w[1] % EV_RING
        if w[1] >= EV_RING:
            w[2] -= w[3][slot]
        w[3][slot] = a
        w[2] += a
        w[1] += 1
        if w[1] >= 2 * EV_RING:
            w[1] -= EV_RING

    def ev_level(c):
        """A window's hops and its level times them: the sum + 32 a point."""
        nc = min(ev[c][1], EV_RING)
        return F32(nc), F32(ev[c][2] + (nc << 8))

    def clampi(i):
        return min(max(i, clo), chi)

    def start(kind, k, ti, tf, length, li, added=False):
        nonlocal t, n, L, inv, lift, add
        if splices is not None:
            splices.append((k, kind, h >> 16, clampi(ti), length))
        t, n, L, inv, lift, add = (
            (clampi(ti) << 16) | tf,
            1,
            length,
            F32(1 / length),
            li,
            added,
        )

    def sh(length):
        return 17 - length.bit_length()

    def sums(base):
        """A hop's sums from `base`: 17 points 4 frames apart of each plane, the planes' mean of the sum of |x[p + 4] - x[p]| and
        of |x[p]|."""
        at = base + 4 * np.arange(17)
        pl, pr = x[at], xr[at]
        e = int(np.sum(np.abs(pl[1:] - pl[:-1]))) + int(
            np.sum(np.abs(pr[1:] - pr[:-1]))
        )
        a = int(np.sum(np.abs(pl[:-1]))) + int(np.sum(np.abs(pr[:-1])))
        return e >> 1, a >> 1

    def refine(o0, end, ep, ap):
        """The attack's point in the hops [o0, end) that the detector found: the first point p (4 frames apart) where
        |x[p + 4] - x[p]| or |x[p + 4]| of the planes (their sum: twice the mean) is above 1/32 of the detector's bound (FLOOR + 4
        times the envelope), one point's share; o0 when none is."""
        te, ta = (4 * ep + FLOOR) >> 4, (4 * ap + FLOOR) >> 4
        for p in range(o0, end, 4):
            de = abs(x[p + 4] - x[p]) + abs(xr[p + 4] - xr[p])
            la = abs(x[p + 4]) + abs(xr[p + 4])
            if de > te or la > ta:
                return p
        return o0

    def percussive():
        """The loop's entry is an attack: the hop from it is FLOOR above 4 times the loop's last hop (the detector's sums)."""
        if hi - lo <= 2 * HOP:
            return True
        if mapped and d > 0:
            return any(abs(q - lo) <= 96 for q in mp)
        before, after = (hi - 1 - HOP, lo) if d > 0 else (lo, hi - 1 - HOP)
        (eb, ab), (ea, aa) = sums(before), sums(after)
        return ea - FLOOR > 4 * eb or aa - FLOOR > 4 * ab

    for b in range(blocks):
        k0 = 32 * b
        if rgs is not None:
            rg = rgs[b]
            arg = abs(rg)
        hi_, gi = h >> 16, g >> 16
        coarse = False
        was = mapped
        mapped = mp is not None and b >= o["map_from"] and max(hi_, gi) < covered
        if (
            mapped != was
        ):  # the queue starts over from the cursors (the feeder or the detector below)
            queue, restart = [], True
            if splices is not None:
                splices.append((k0, "map" if mapped else "live", hi_))
        if parked and not (mapped and queue and (queue[0] - bound) * d < 0):
            parked = False
        if not o["env"]:
            dg0 = dg
            dg = (
                max(F32(dg - F32(0.5)), F32(0))
                if parked
                else min(F32(dg + F32(0.5)), F32(1))
            )
        if n == 0:
            while queue:
                if (queue[0] - bound) * d >= 0:
                    queue.pop(0)
                elif mapped and not parked and (hi_ - queue[0]) * d >= 0:
                    # a head past the next onset: it is the last one
                    P = queue.pop(0)
                    hold, stage = HOLD, 0
                    if splices is not None:
                        splices.append((k0, "early", P))
                else:
                    break
            sp = queue[0] if queue else bound
            kind = "onset" if queue else ("wrap" if wrap else "end")
            dist_g = (sp - gi) * d
            if rev and queue:
                # in reverse the queue holds attacks, and the sync point is RUN samples before one: of grid frames for the grid,
                # of head frames for the head
                att = sp
                dist_g -= (arg >> 8) * (RUN >> 8)
                sp = att + (arh >> 8) * (RUN >> 8)
                rti = (
                    sp  # where the head starts its run-in: not above the attack before
                )
                if att < P:
                    rti = min(rti, max(P - 64, att + 64))
            if wsync == 2 and dist_g > (arg >> lwsh) + (arg >> 11):
                wsync = 0
            elif wsync == 1 and dist_g > arg >> 10:
                # the head is at the entry and the grid is not: it slowed under the wrap's splice, and wraps here with the head
                g, gi, wsync = entry << 16, entry, 0
                dist_g = (sp - gi) * d
                if splices is not None:
                    splices.append((k0, "snap", entry))
            owed = wsync == 3
            if (
                owed
            ):  # the grid wrapped under another splice: the wrap's splice starts now
                sp, kind, dist_g, wsync = bound, "wrap", 0, 0
            started = wtrig = busy = False
            runin = rev and hi_ > P  # the head runs in to the last attack
            if mapped and kind == "onset" and not o["env"]:
                # the wait at the sync point: a head held there is silent
                if parked:
                    busy = True
                    if dg0 == 0:
                        hold_at = rti if rev else sp - (arh >> 9)
                        h = hi_ = clampi(hold_at) << 16
                        hi_ >>= 16
                elif rev:
                    if (
                        not runin
                        and (hi_ - rti) <= (arh >> 10)
                        and dist_g > arg >> 9
                        and hi_ > att
                    ):
                        parked = busy = True
                        dg = max(F32(dg0 - F32(0.5)), F32(0))
                        if splices is not None:
                            splices.append((k0, "park", hi_))
                elif (sp - hi_) <= (arh >> 9) + (arh >> 10) and dist_g > arg >> 8:
                    parked = busy = True
                    dg = max(F32(dg0 - F32(0.5)), F32(0))
                    if splices is not None:
                        splices.append((k0, "park", hi_))
            if kind == "onset" and rev:
                # In reverse the head starts RUN samples of its frames above the attack when the grid is RUN samples before it, over
                # RSYNC samples: it plays the hit's body to its cut in one piece, and reaches the attack with the grid (not from above
                # the attack before, which it must not replay; a head that still runs in to that one waits).
                if dist_g <= (arg >> 11) and not runin:
                    queue.pop(0)
                    if gi > att and hi_ > att:
                        ti = rti
                        if parked and dg0 == 0:
                            h = clampi(ti) << 16  # from silence: no splice
                            hi_ = h >> 16
                            if splices is not None:
                                splices.append((k0, "unpark", clampi(ti)))
                        elif abs(hi_ - ti) > 16:
                            start("sync", k0, ti, 0, RSYNC, o["classes"][3][2])
                        P, hold, stage, started = att, HOLD, 0, True
                    if parked:
                        parked, dg = False, min(F32(dg0 + F32(0.5)), F32(1))
            elif kind == "onset" and mapped:
                if dist_g <= arg >> 9:  # SYNC + PRE + 16 samples
                    queue.pop(0)
                    m = -(rh * (SYNC + PRE))
                    if parked and dg0 == 0:
                        h = (clampi(sp + (m >> 16)) << 16) | (m & 0xFFFF)
                        hi_ = h >> 16
                        if splices is not None:
                            splices.append((k0, "unpark", h >> 16))
                    elif abs(hi_ - gi) > TOL and (sp - hi_) * d > 0:
                        start("sync", k0, sp + (m >> 16), m & 0xFFFF, SYNC, F32(0))
                    P, hold, stage, started = sp, HOLD, 0, True
                    if parked:
                        parked, dg = False, min(F32(dg0 + F32(0.5)), F32(1))
            elif kind == "onset":
                if dist_g <= (arg >> 10) + (arg >> 11):  # SYNC + 32 samples
                    queue.pop(0)
                    if abs(hi_ - gi) > TOL and (sp - hi_) * d > 0:
                        # t starts as many samples of head frames before the onset as the grid is from it (whole frames, as the
                        # head's own fraction would soften the attack), SYNC at least
                        f = F32(F32(F32(dist_g) * F32(arh)) * ev_recip(arg))
                        m = -d * max(int(f) << 16, arh << 6)
                        start("sync", k0, sp + (m >> 16), m & 0xFFFF, SYNC, F32(0))
                    P, hold, stage, started = sp, HOLD, 0, True
            elif kind == "wrap" and not wsync:
                avail = (entry - clo) if d > 0 else (chi - entry)
                if avail > arh >> lwsh:
                    # a wrap that is late for its splice (another splice ran, or the grid sped up) waits for an onset's splice
                    late = dist_g < (arg >> lwsh) - (arg >> 11)
                    wl, wsh = (SYNC, 10) if late else (lw, lwsh)
                    if dist_g <= (arg >> wsh) + (arg >> 11):
                        m = -(rh * wl)
                        start("wrap", k0, entry + (m >> 16), m & 0xFFFF, wl, WRAP_LIFT)
                        started = True
                elif dist_g <= arg >> 11:
                    start("wrap", k0, entry, 0, lw, F32(0), True)
                    started = True
                # three blocks before that, a loop that does not start on an attack: a search joins its end to its start
                # (the entry is looked at once a wrap, a block before, and no search starts in that block)
                if not started and stage == 0:
                    due = (arg >> lwsh) + (arg >> 9)
                    if perc == 0:
                        if dist_g <= due + (arg >> 11) + 1:
                            perc, busy = 1 if percussive() else 2, True
                    else:
                        wtrig = perc == 2 and dist_g <= due
                if started:
                    perc = 0
                    scan, valid, refr, queue = entry, 0, REFR, []
                    P, hold, stage, wsync = entry, HOLD, 0, 2 if owed else 1
            if started or busy:
                pass
            elif stage == 3 and wmode:
                stage = 0
                if kind == "wrap":
                    # the wrap of a sustained loop: at least the XFD splice, and the old head fades out inside the sample
                    _, length, li = o["classes"][cls]
                    length = max(length, lw)
                    hroom = (chi - hi_) if d > 0 else (hi_ - clo)
                    if length == 1024 and hroom < (arh >> 6) + 32:
                        length = 512
                    if length == 512 and hroom < (arh >> 7) + 32:
                        length = 256
                    if length == 256 and hroom < (arh >> 8) + 32:
                        length = 64
                    start("wrap", k0, TS, h & 0xFFFF, length, li)
                    perc = 0
                    scan, valid, refr, queue = entry, 0, REFR, []
                    P, hold, wsync = entry, HOLD, 2
            elif stage == 3:
                stage = 0
                _, length, li = o["classes"][cls]
                ok = True
                if kind != "end":
                    # the splice ends before the sync point's splice starts
                    while length > 256 and dist_g < (arg >> sh(length)) + (arg >> 9):
                        length >>= 1
                    ok = dist_g >= (arg >> 8) + (arg >> 9)
                # the new head has room before the sync point for this splice and the next search (the end of a one-shot: this splice)
                room = (sp - TS) * d - (1 if kind == "end" else 128)
                more = 0 if kind == "end" else (arh >> 8) + (arh >> 10)
                while length > 256 and room < (arh >> sh(length)) + more:
                    length >>= 1
                # and the old head fades out before it
                hroom = (sp - hi_) * d
                if length == 1024 and hroom < (arh >> 6) + 32:
                    length = 512
                if length == 512 and hroom < (arh >> 7) + 32:
                    length = 256
                if length == 256 and hroom < (arh >> 8) + 32:
                    length = 64
                if o["noself"] and abs(TS - hi_) <= 1:
                    swait = SELFWAIT  # the search found the head itself: no splice
                elif ok:
                    start("ola", k0, TS, h & 0xFFFF, length, li)
            elif stage == 2:
                # the fine search around CB: the head's segment a block on, normalised (no detector in this block either)
                stage, coarse = 3, True
                hp = clampi((h + 32 * rh) >> 16)
                CB += hp - hp0
                off = FI_OFF if d < 0 else 0
                last = frames - (FI_OFF + 1)
                found, bc, be, et = False, F32(0), F32(1), F32(0)
                TS = min(max(CB, cmin), cmax)
                if last >= 0:
                    tb = min(max(hp - off, 0), last)
                    ref = xf[tb + FI_GAP * np.arange(FI_PTS)]
                    for v in ref:
                        et = F32(et + F32(v * v))
                    for dl in range(-FI_R, FI_R + 1):
                        ts = CB + dl
                        c = ts - off
                        if not (cmin <= ts <= cmax and 0 <= c <= last):
                            continue
                        seg = xf[c + FI_GAP * np.arange(FI_PTS)]
                        co, en = F32(0), F32(0)
                        for v, r in zip(seg, ref, strict=True):
                            co = F32(co + F32(r * v))
                            en = F32(en + F32(v * v))
                        en = F32(en + EBIAS)
                        if co > 0 and F32(F32(co * co) * be) > F32(F32(bc * bc) * en):
                            found, TS, bc, be = True, ts, co, en
                q = F32(be * F32(et + EBIAS))
                c2 = F32(bc * bc)
                cls = 3
                if found:
                    cls = next(
                        k
                        for k, (least, _, _) in enumerate(o["classes"])
                        if c2 >= F32(least * q)
                    )
            elif stage == 0:
                near = swait == 0 and (sp - hi_) * d <= (arh >> 6) + (arh >> 9) + 128
                trig = (
                    (abs(hi_ - gi) > DRIFT and hold == 0) or near or not lo <= hi_ < hi
                )
                if wtrig or (
                    trig
                    and not runin
                    and (
                        kind == "end"
                        or dist_g >= (arg >> 8) + (arg >> 9) + (arg >> 10) + (arg >> 11)
                    )
                ):
                    # the coarse search around the grid, in the window the onsets leave
                    coarse, stage, wmode = True, 2, wtrig
                    hp0 = clampi((h + 32 * rh) >> 16)
                    gp = (g + 64 * rg) >> 16
                    far = sp - d * (128 + (arh >> 7) + (arh >> 10))
                    if kind == "end":
                        far = sp - d * (1 + (arh >> 8) + (arh >> 11))
                    pg = P + d * GUARD
                    cmin, cmax = (pg, far) if d > 0 else (far, pg)
                    if mapped and cmin > cmax and not wtrig and lo <= hi_ < hi:
                        # no room between the last onset and the next: no search
                        coarse, stage, swait = False, 0, SELFWAIT
                    if stage:
                        if cmin > cmax:
                            r288 = (arh >> 8) + (arh >> 11)
                            cmin, cmax = (
                                (lo, hi - 1 - r288) if d > 0 else (lo + r288, hi - 1)
                            )
                            if cmin > cmax:
                                cmin = cmax = min(max(gp, lo), hi - 1)
                        cmin, cmax = max(cmin, clo), min(cmax, chi)
                        if (
                            wmode
                        ):  # around the grid one loop back, anywhere in the sample
                            gp, cmin, cmax = gp - d * wrap, clo, chi
                        C = min(max(gp, cmin), cmax)
                        off = CO_OFF if d < 0 else 0
                        last = frames - (CO_OFF + 1)
                        CB = C
                        if last >= 0:
                            tb = min(max(hp0 - off, 0), last)
                            ref = xf[tb + CO_GAP * np.arange(CO_PTS)]
                            base = C - off - 480
                            buf = xf[
                                np.clip(
                                    base + CO_GAP * np.arange(CO_N + CO_PTS - 1),
                                    0,
                                    frames - 1,
                                )
                            ]
                            # the starts inside the window and the sample
                            j0 = max((max(cmin - off, 0) - base + 15) >> 4, 0)
                            j1 = min((min(cmax - off, last) - base) >> 4, CO_N - 1)
                            en = F32(0)
                            for v in buf[j0 : j0 + CO_PTS]:
                                en = F32(en + F32(v * v))
                            bc, be = F32(0), F32(1)
                            for j in range(j0, j1 + 1):
                                if j > j0:
                                    u, v = buf[j - 1], buf[j + CO_PTS - 1]
                                    en = F32(F32(en - F32(u * u)) + F32(v * v))
                                co = F32(0)
                                for v, r in zip(buf[j : j + CO_PTS], ref, strict=True):
                                    co = F32(co + F32(r * v))
                                eb = F32(en + EBIAS)
                                if co > 0 and F32(F32(co * co) * be) > F32(
                                    F32(bc * bc) * eb
                                ):
                                    bc, be, CB = co, eb, base + CO_GAP * j + off
            if hold:
                hold -= 1
            if swait:
                swait -= 1
        # the detector
        # (under a wrap's splice once the grid has wrapped it runs again, from the entry: t is the head there)
        if mapped and (not wsync or (wsync == 2 and n)):
            # the map's feeder: the onsets between `scan` and the further cursor's lead, in the order of play, while the queue
            # has room
            if wsync:
                hi_ = t >> 16
            front = max(hi_ * d, gi * d) * d
            fast = max(arh, arg)
            lead = (fast >> 5) + (fast >> 7) + MAPLEAD
            if restart or (front - scan) * d > 0 or (scan - front) * d > lead + 4096:
                scan, queue, restart = front, [], False
            to = front + d * lead
            to = min(to, hi - 1) if d > 0 else max(to, lo)
            if d > 0:
                new = [q for q in mp if scan < q <= to]
            else:
                new = [q for q in reversed(mp) if to <= q < scan]
            for q in new:
                if len(queue) >= QMAX:
                    break
                queue.append(q)
                scan, stage = q, 0
                if splices is not None:
                    splices.append((k0, "onset", q))
            else:
                if (to - scan) * d > 0:
                    scan = to
        elif o["onsets"] and (not wsync or (wsync == 2 and n)) and not coarse:
            if wsync:
                hi_ = t >> 16
            front = max(hi_ * d, gi * d) * d
            fast = max(arh, arg)
            lead = (fast >> 5) + (fast >> 7)
            if restart or (front - scan) * d > 0 or (scan - front) * d > lead + 4096:
                restart = False
                scan, valid, refr, queue = front, 0, REFR, []
            for _ in range(HOPS):
                if (scan - front) * d >= lead:
                    break
                if (d > 0 and scan + HOP >= hi) or (d < 0 and scan - HOP < lo):
                    # a reversed one-shot whose first frames are loud ends on an attack
                    if rev and not wrap and not endmark and valid and hc >= 2:
                        endmark = True
                        if (
                            ring[-1][1] + ring[-2][1] > 8 * FLOOR
                            and lo < front
                            and len(queue) < QMAX
                        ):
                            queue.append(lo)
                            if splices is not None:
                                splices.append((k0, "onset", lo))
                    break
                e1, a1 = sums(scan if d > 0 else scan - HOP)
                e, eprev = e1 + eprev, e1
                a, aprev = a1 + aprev, a1
                # the last RING hops' own sums and their totals
                if not valid:
                    ring, hc, s8e, s8a, sde, sda, se0, sa0, se1, sa1 = (
                        [],
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                    )
                ring.append((e1, a1))
                hc += 1
                s8e, s8a = s8e + e1, s8a + a1
                if hc > RING:
                    oe, oa = ring.pop(0)
                    s8e, s8a = s8e - oe, s8a - oa
                if rev:
                    # reverse: two hops against the two below them (the attack's first frame is the loud hops' low edge)
                    if not valid:
                        valid = 1
                    elif refr:
                        refr -= 1
                    elif hc >= 4 and len(queue) < QMAX:
                        (e3, a3), (e2, a2), (e1_, a1_), (e0, a0) = ring[-4:]
                        if (e3 + e2) - FLOOR > 4 * (e1_ + e0) or (
                            a3 + a2
                        ) - FLOOR > 4 * (a1_ + a0):
                            if scan + HOP < front:
                                queue.append(scan + HOP)
                                if splices is not None:
                                    splices.append((k0, "onset", scan + HOP))
                            refr, stage = REFR, 0
                    scan += d * HOP
                    continue
                if o["slow"] and d > 0 and hc >= RING:
                    # the slow detector: the RING hops against 1.5 times their envelope of RING to 2 RING hops before (it falls 1/64
                    # a hop), at the first hop that is as loud by itself
                    if (
                        valid
                        and not refr
                        and len(queue) < QMAX
                        and se1
                        and (
                            2 * (s8e - 4 * FLOOR) > 3 * se1
                            or 2 * (s8a - 4 * FLOOR) > 3 * sa1
                        )
                    ):
                        j = next(
                            (
                                i
                                for i, q in enumerate(ring)
                                if 16 * q[0] > 3 * se1 or 16 * q[1] > 3 * sa1
                            ),
                            RING - 1,
                        )
                        onset = scan - (RING - 1 - j) * HOP
                        if onset > front:
                            queue.append(onset)
                            refr, stage = REFR, 0
                            if splices is not None:
                                splices.append((k0, "slow", onset))
                    sde = max(s8e, sde - (sde >> 6))
                    sda = max(s8a, sda - (sda >> 6))
                    if refr:  # after an onset the envelope is the hit's own level
                        se1, sa1, se0, sa0 = sde, sda, sde, sda
                    elif hc % RING == 0:
                        se1, sa1, se0, sa0 = se0, sa0, sde, sda
                if not valid:
                    env, enva, envp, envap, valid = e, a, e, a, 1
                else:
                    if refr:
                        refr -= 1
                    elif (e - FLOOR > 4 * envp or a - FLOOR > 4 * envap) and len(
                        queue
                    ) < QMAX:
                        # the hop before held the attack's start when its own sums were already half way up
                        early = (e - e1) - FLOOR > envp or (a - a1) - FLOOR > envap
                        onset = scan - d * HOP if early else scan
                        if d > 0:
                            onset = refine(onset, scan + HOP, envp, envap)
                        queue.append(onset)
                        refr, stage = REFR, 0
                        if splices is not None:
                            splices.append((k0, "onset", onset))
                    envp, envap = env, enva
                    env = max(e, env - (env >> 4))
                    enva = max(a, enva - (enva >> 4))
                scan += d * HOP
        # the envelope gain
        if o["env"] and d < 0:
            egx = F32(0)
        elif o["env"] and not coarse:
            if moved:
                ev["h"] = [ev["t"][0], ev["t"][1], ev["t"][2], list(ev["t"][3])]
                moved, fill = False, 0
            cur = dict(h=h >> 16, g=g >> 16, t=t >> 16)
            if n == 1:
                ev["t"][:3] = [cur["t"], 0, 0]
                k = min(EV_RING, cur["t"] // EV_HOP)
                if cur["t"] >= P:
                    k = min(k, (cur["t"] - P) // EV_HOP)
                fill = k
            filling = n and fill
            if filling:
                for j in range(fill, max(fill - EV_FILL, 0), -1):
                    ev_hop("t", ev["t"][0] - j * EV_HOP)
                fill = max(fill - EV_FILL, 0)
            for c in "hgt" if n and not filling else "hg":
                w, f = ev[c], cur[c]
                if not 0 <= f - w[0] < EV_JUMP:
                    w[:3] = [f, 0, 0]
                    continue
                for _ in range(EV_HOPS):
                    if f - w[0] < EV_HOP:
                        break
                    base = w[0]
                    w[0] += EV_HOP
                    if 0 <= P - base < EV_HOP:
                        w[1] = w[2] = 0  # the hop with the last onset starts the window
                    ev_hop(c, base)
            xg = F32(0)
            sync, evp = evp != P, P
            if sync:
                egx = xg
            else:
                if not wsync and ev["h"][1] and ev["g"][1] and not (n and L <= SYNC):
                    (nh, ah), (ng, ag) = ev_level("h"), ev_level("g")
                    num, den = F32(ag * nh), F32(ah * ng)
                    if n and ev["t"][1]:
                        nt, at_ = ev_level("t")
                        num = F32(num * nt)
                        a_, b_ = F32(ah * nt), F32(at_ * nh)
                        wl = F32(F32(n) * inv)
                        den = F32(F32(a_ + F32(F32(b_ - a_) * wl)) * ng)
                    tgt = F32(num * ev_recip(den))
                    tgt = min(max(tgt, F32(0.25)), F32(4))
                    xg = F32(tgt - F32(1))
                    if f32_bits(0x3F63D70A) < tgt < f32_bits(0x3F8F5C29):
                        xg = F32(0)
                    ahead = cur["h"] - cur["g"]  # in a loop the short way round
                    if ahead > wrap >> 1:
                        ahead -= wrap
                    if ahead < -(wrap >> 1):
                        ahead += wrap
                    near = min(max(abs(ahead) - EV_NEAR, 0), EV_FULL)
                    xg = F32(xg * F32(near / EV_FULL))
                    xg = max(xg, F32(0)) if ahead > 0 else min(xg, F32(0))
                egx = F32(egx + F32(F32(xg - egx) * F32(0.5)))
        # 32 samples
        hs, ts_, ws = (np.zeros(32, np.int64) for _ in range(3))
        count = 32
        g0 = g >> 16
        for i in range(32):
            hs[i] = h
            if n:
                ts_[i], ws[i] = t, n
                t = (clampi((t + rh) >> 16) << 16) | ((t + rh) & 0xFFFF)
                n += 1
                if n > L:
                    h, n = t, 0
                    moved = True
                else:
                    h = (clampi((h + rh) >> 16) << 16) | ((h + rh) & 0xFFFF)
            else:
                h = (clampi((h + rh) >> 16) << 16) | ((h + rh) & 0xFFFF)
            g += rg
            if wrap:
                gi_, gf = g >> 16, g & 0xFFFF
                if gi_ >= hi:
                    gi_ -= wrap
                if gi_ < lo:
                    gi_ += wrap
                g = (min(max(gi_, lo), hi - 1) << 16) | gf
            elif not lo <= g >> 16 < hi:
                count, ending = i + 1, b
                break

        # the grid wrapped in this block (it came back behind its start): the wrap's splice is done, or owed when none was started
        # (the grid was inside the region: a turn of START or LEN did not move the region off it)
        if wrap and ((g >> 16) - g0) * d < 0:
            if wsync == 1:
                wsync = 2
            elif wsync == 0 and lo <= g0 < hi:
                wsync = 3

        def read(pos):
            i = pos >> 16
            a = xo[i] / F32(32768)
            bb = xo[np.minimum(i + 1, chi)] / F32(32768)
            return a + (bb - a) * ((pos & 0xFFFF).astype(np.float32) / F32(65536))

        if (
            "trace" in o
        ):  # (tests) the cursors of each sample: the head, t and the splice's sample number, L and `add`
            o["trace"].append(
                (hs[:count] >> 16, ts_[:count] >> 16, ws[:count].copy(), L, add)
            )
        y = read(hs[:count])
        on = ws[:count] > 0
        if on.any():
            yh = y[on]
            yv = (ws[:count][on] - 1).astype(np.float32) * inv - F32(0.5)
            y2 = yv * yv
            p = B7 * y2
            p = (p + B5) * y2
            p = (p + B3) * y2
            p = (p + B1) * yv
            w = p + F32(0.5)
            yt = read(ts_[:count][on])
            if add:
                y[on] = (yh - yh * w) + yt
            else:
                ym = (yt - yh) * w + yh
                u = ((F32(1) - w) * w) * lift
                y[on] = ym * u + ym
        blk = np.zeros(32, np.float32)
        blk[:count] = y
        gain = F32(STOCK_GAIN * dg0)
        step = (
            F32(STOCK_STEP * dg0) if ending == b else F32(F32(dg0 - dg) * STOCK_GAIN_32)
        )
        if o["env"]:
            e0 = F32(egx0 + F32(1))
            gain = F32(STOCK_GAIN * e0)
            step = (
                F32(STOCK_STEP * e0)
                if ending == b
                else F32(F32(egx0 - egx) * STOCK_GAIN_32)
            )
            egx0 = egx
        for i in range(32):
            blk[i] = F32(blk[i] * gain)
            gain = F32(gain - step)
        out[k0 : k0 + 32] = blk
        if ending is not None:
            break
    return out
