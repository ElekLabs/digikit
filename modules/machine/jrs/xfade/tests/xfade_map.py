"""Model of jrs/xfade's sample scan (src/map_scan.c, which it matches word for word): the onset map of a sample, the sorted list of
frames at which a hit or a note starts. The time stretch (xfade_model.stretch, `opts` map) takes its sync points from it.

One streaming pass, integers only. Mono: the mean of the planes. A hop is 64 frames; its three sums are |x| (level),
|x[n] - x[n-1]| (mid) and |x[n] - 2 x[n-1] + x[n-2]| (high), each also in 8 sub-sums of 8 frames.
- Hard onset at hop k (looked at when hop k + 1 is in, 4 hops after the last one at the earliest): the level of the two hops is
  above 2 FLOOR and a band's two-hop sum less 2 FLOOR is more than 3 times twice the mean of the 8 hops that end a hop before k and
  1.5 times the largest two-hop sum of the 32 hops before that (43 ms: a beat of a chord does not fire; nor does the same hit
  again at the same level within that time); or a mid or high band alone 1.5 times both (a hat under a crash). The sample's first
  hop is an onset when it is not silent.
- Its frame: the first 8-frame sub-sum of the strongest band, from the hop before k, that is at least 1/6 of the largest of the
  three hops and 3/16 of the reference.
- A repeat is no onset: within 2048 frames of the last hard onset, when the level did not rise by itself, the 256 frames from
  hop k + 2 against the same frames one gap back (the gap of the two onsets, 64 frames either way, 64 points 4 frames apart):
  a squared correlation of 0.64 or more is the next period of a low note, not a hit. (So a hop is looked at 5 hops late.)
- Soft onset (a note that starts under ringing ones): the time stretch's slow detector, 8 hops against 1.5 times their envelope of
  8 to 16 hops before, at the first of them that is as loud by itself; not from 2 hops before to 16 hops after a hard onset.
- Onsets closer than 256 frames are one. At most CAP onsets: `covered` is the frame of the first onset left out (else the frames
  scanned), and the stretch uses its live detector from there.
A map word is frame | strength << 28 (strength 0 .. 15: the strongest band's ratio to its reference / 16, for later use)."""

import numpy as np

HOP = 64
SUB = 8
MINGAP = 4
FLOOR = 6 * 64
HIST = 40  # hops of sums kept
CAP = 256
NEAR = 256  # frames: onsets closer than this are one
REPEAT = 2048  # frames after a hard onset in which a repeat is looked for
PCM_RING = 4096
PEND = 16
LATE = 5  # hops a hop's hard onset is decided after it


class Scan:
    def __init__(self, channels=1, cap=CAP):
        self.ch = channels
        self.cap = cap
        self.n = 0  # frames taken
        self.p1 = self.p2 = None
        self.acc = [0, 0, 0]
        self.sub = [[0] * SUB for _ in range(3)]
        self.hist = [[0, 0, 0] for _ in range(HIST)]  # hop k at k % HIST
        self.subs = [
            [[0] * SUB for _ in range(3)] for _ in range(8)
        ]  # the last hops' sub-sums, hop k at k % 8
        self.ring = [0] * PCM_RING
        self.hops = 0
        self.last = -MINGAP  # the hop of the last hard onset
        self.lastpos = -REPEAT  # its frame
        self.pend = []  # (frame, strength, hard) not yet final, ascending
        self.out = []  # map words
        self.covered = None
        # the soft detector
        self.sde = self.sda = self.se0 = self.sa0 = self.se1 = self.sa1 = 0
        self.refr = 16
        self.hard_hops = []  # hops of the last hard onsets

    # -- the stream
    def feed(self, left, right=None):
        """Frames of the planes (int arrays). Returns False once the map is full (no more frames are needed)."""
        x = np.asarray(left).astype(np.int64)
        if right is not None:
            x = (x + np.asarray(right).astype(np.int64)) >> 1
        for v in x.tolist():
            if self.covered is not None:
                return False
            self._frame(v)
        return self.covered is None

    def _frame(self, v):
        if self.p1 is None:
            self.p1 = self.p2 = v
        d1 = v - self.p1
        d2 = d1 - (self.p1 - self.p2)
        self.p2, self.p1 = self.p1, v
        j = (self.n & (HOP - 1)) >> 3
        self.sub[0][j] += abs(v)
        self.sub[1][j] += abs(d1)
        self.sub[2][j] += abs(d2)
        self.ring[self.n & (PCM_RING - 1)] = v
        self.n += 1
        if self.n & (HOP - 1) == 0:
            self._hop()

    def _hop(self):
        k = self.hops
        for b in range(3):
            self.hist[k % HIST][b] = sum(self.sub[b])
            self.subs[k % 8][b] = self.sub[b]
            self.sub[b] = [0] * SUB
        self.hops = k + 1
        if k >= LATE:
            self._hard(k - LATE)
        if k >= LATE + 3:
            self._soft(k - LATE - 3)
        self._final((k - 32) * HOP)

    def finish(self):
        """The end of the sample: (map words, covered)."""
        if self.covered is None:
            for k in range(max(self.hops - LATE, 0), self.hops - 1):
                self._hard(k)
            for k in range(max(self.hops - LATE - 3, 0), self.hops):
                self._soft(k)
            self._final(self.n + 1)
        if self.covered is None:
            self.covered = self.n
        return self.out, self.covered

    # -- hard onsets
    def _h(self, k, b):
        return self.hist[k % HIST][b]

    def _hard(self, k):
        if k - self.last < MINGAP:
            return
        s = [self._h(k, b) + self._h(k + 1, b) for b in range(3)]
        if s[0] < 2 * FLOOR:
            return
        lo, hi = max(k - 9, 0), max(k - 1, 0)
        r = [0, 0, 0]
        cr = [0, 0, 0]
        for b in range(3):
            if hi > lo:
                r[b] = 2 * (sum(self._h(i, b) for i in range(lo, hi)) // (hi - lo))
            for i in range(max(k - 33, 0), k - 2):
                cr[b] = max(cr[b], self._h(i, b) + self._h(i + 1, b))
        hard = k == 0
        level = False
        mask = False
        for b in range(3):
            t = s[b] - 2 * FLOOR
            if t > 3 * r[b] and 2 * t > 3 * cr[b]:
                hard = True
                if b == 0:
                    level = True
            if b and 2 * t > 3 * max(r[b], cr[b]):
                mask = True
        if not (hard or mask):
            return
        ratio, band = -1, 0
        for b in range(3):
            q = (16 * s[b]) // max(r[b], 2 * FLOOR)
            if q > ratio:
                ratio, band = q, b
        # the frame: the first sub-sum of the strongest band, from the hop before k
        k0 = max(k - 1, 0)
        subs = []
        for i in range(k0, k + 2):
            subs += self.subs[i % 8][band]
        thr = max(max(subs) // 6, (3 * r[band]) // 16)
        j = 0
        while subs[j] < thr and j < len(subs) - 1:
            j += 1
        pos = k0 * HOP + j * SUB
        gap = pos - self.lastpos
        self.hard_hops = [h for h in self.hard_hops if k - h < 32] + [pos // HOP]
        if (
            k
            and not level
            and NEAR <= gap < REPEAT
            and self._repeat((k + 6) * HOP, gap)
        ):
            return  # (no soft onset there either)
        self.last, self.lastpos = k, pos
        self._push(pos, min(ratio >> 4, 15))

    def _repeat(self, end, gap):
        """The 256 frames before `end` are the frames one gap (64 frames either way) before them again."""
        if end > self.n:
            return False
        a = [self.ring[(end - 256 + 4 * i) & (PCM_RING - 1)] >> 4 for i in range(64)]
        ea = sum(v * v for v in a)
        for lag in range(gap - 64, gap + 65, 2):
            if end - 256 - lag < 0 or lag + 256 > PCM_RING:
                continue
            bq = [
                self.ring[(end - 256 - lag + 4 * i) & (PCM_RING - 1)] >> 4
                for i in range(64)
            ]
            c = sum(u * v for u, v in zip(a, bq, strict=True))
            if c <= 0:
                continue
            eb = sum(v * v for v in bq)
            sh = 0
            while (c | ea | eb) >> sh >= 4096:
                sh += 1
            c, e1, e2 = c >> sh, ea >> sh, eb >> sh
            if 25 * c * c >= 16 * e1 * e2 and e1 and e2:
                return True
        return False

    # -- soft onsets (xfade_model.stretch's slow detector)
    def _soft(self, k):
        if k < 8:
            return
        s8a = sum(self._h(i, 0) for i in range(k - 7, k + 1))
        s8e = sum(self._h(i, 1) for i in range(k - 7, k + 1))
        if any(-2 <= k - h < 16 for h in self.hard_hops):
            self.refr = max(self.refr, 1)
        if (
            not self.refr
            and self.se1
            and (
                2 * (s8e - 8 * FLOOR) > 3 * self.se1
                or 2 * (s8a - 8 * FLOOR) > 3 * self.sa1
            )
        ):
            j = 7
            for i in range(8):
                if (
                    16 * self._h(k - 7 + i, 1) > 3 * self.se1
                    or 16 * self._h(k - 7 + i, 0) > 3 * self.sa1
                ):
                    j = i
                    break
            ratio = max((16 * s8e) // max(self.se1, 1), (16 * s8a) // max(self.sa1, 1))
            self._push((k - 7 + j) * HOP, min(ratio >> 4, 15))
            self.refr = 16
        self.sde = max(s8e, self.sde - (self.sde >> 6))
        self.sda = max(s8a, self.sda - (self.sda >> 6))
        if self.refr:
            self.refr -= 1
            self.se1, self.sa1, self.se0, self.sa0 = (
                self.sde,
                self.sda,
                self.sde,
                self.sda,
            )
        elif k % 8 == 0:
            self.se1, self.sa1, self.se0, self.sa0 = (
                self.se0,
                self.sa0,
                self.sde,
                self.sda,
            )

    # -- the list
    def _push(self, pos, strength):
        i = len(self.pend)
        while i and self.pend[i - 1][0] > pos:
            i -= 1
        self.pend.insert(i, (pos, strength))
        if len(self.pend) > PEND:
            self._final(self.pend[0][0] + 1)

    def _final(self, horizon):
        """Onsets before `horizon` are final: closer than NEAR to the last is the same one."""
        while self.pend and self.pend[0][0] < horizon and self.covered is None:
            pos, st = self.pend.pop(0)
            if self.out:
                lp, ls = self.out[-1] & 0x0FFFFFFF, self.out[-1] >> 28
                if pos - lp < NEAR:
                    self.out[-1] = lp | max(ls, st) << 28
                    continue
            if len(self.out) >= self.cap:
                self.covered = pos
                return
            self.out.append(pos | st << 28)


def scan(left, right=None, cap=CAP, chunk=1024):
    """The map of a sample: (frames of its onsets, covered)."""
    s = Scan(1 if right is None else 2, cap)
    for a in range(0, len(left), chunk):
        if not s.feed(
            left[a : a + chunk], None if right is None else right[a : a + chunk]
        ):
            break
    words, covered = s.finish()
    return [w & 0x0FFFFFFF for w in words], covered


def words(left, right=None, cap=CAP):
    s = Scan(1 if right is None else 2, cap)
    s.feed(left, right)
    return s.finish()
