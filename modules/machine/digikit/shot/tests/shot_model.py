"""digikit/shot on the concrete SHARC+ core through core/dsp-voice (the real adapter, the Python rig), against a float32 model of the stereo PCM16 reader:
the generator of the reference tables of `tests/dsp/shot.dsp.ts` (`uv run python -m tools.devtools.rig_refs modules/machine/digikit/shot`, see rig_refs_gen.py). It asserts that
the routine equals the model before it writes a table. The checks themselves run on the SHARC-only rig."""

import numpy as np
from support import fine_reader_ref
from support.machine_rig import MachineRig, nw
from support.sample_pool import PLANE_L, PLANE_R, pack, pcm, publish

from tools.patchkit.dsp_sample_ref import Cursor, stereo_linear_block

MODULE = "digikit/shot"


FRAMES = 200


RATE_HZ = 48000


TOKEN = 7


REV, REV_L, FWD_L, FWD = (mode << 8 for mode in range(4))  # the PLAY word: mode * 256


STOCK_GAIN = np.uint32(0x3ECF1AA0).view(np.float32)  # DK_SAMPLE_STOCK_GAIN, 0.4045


STOCK_STEP = np.uint32(0x3C55C8E7).view(np.float32)  # G / 31, the end ramp step


LEFT, RIGHT = pcm(1), pcm(2)


class Shot:
    def __init__(self, device="dt2", index=0, channels=2, frames=FRAMES, rate=RATE_HZ):
        self.rig = MachineRig(MODULE, device)
        self.index = index
        self.channels = channels
        self.frames = frames
        self.src_rate = rate
        self.left = LEFT[:frames]
        self.right = self.left if channels == 1 else RIGHT[:frames]
        d = self.rig.built.data
        self.rec = nw(d["_shot_sample_rec"]) + 8 * index
        self.ctl = nw(d["_shot_sample_ctl"]) + 4 * index
        self.state = nw(self.rig.built.state)
        poke = self.rig.sess.poke
        for k, w in enumerate(pack(self.left)):
            poke(PLANE_L + k, w)
        for k, w in enumerate(pack(self.right)):
            poke(PLANE_R + k, w)
        self.publish()

    def publish(self, token=TOKEN, rec=None, plane_l=PLANE_L, plane_r=PLANE_R):
        """Publish a record: this entry's by default, or `rec` (a record address) with its own planes."""
        publish(
            self.rig.sess.poke,
            self.rec if rec is None else rec,
            0,
            self.frames,
            self.src_rate,
            self.channels,
            token,
            plane_l,
            plane_r,
        )

    def words(self, params):
        """`params` as the rig takes them: on the stock TUNE knob a semitone is 256, the module's own unit is 3/8 of one."""
        if "pitch" in params and self.rig.by_id["pitch"].voice_knob is not None:
            offset = (params["pitch"] - 0x4000) * 3
            assert offset % 8 == 0, params["pitch"]
            return {**params, "pitch": 0x4000 + offset // 8}
        return params

    def count(self):
        return self.rig.sess.peek(self.ctl + 1) or 0

    def cursor(self):
        return [self.rig.sess.peek(self.state + k) or 0 for k in range(6)]

    def start(self, note=60, params=None, vel=100):
        """Set the parameters and trigger a note; `step` renders the blocks."""
        r = self.rig
        r.set_params(
            self.words(
                {
                    "smp": self.index << 8,
                    "start": 0,
                    "end": 0x7F00,
                    "play": FWD,
                    "pitch": 0x4000,
                    **(params or {}),
                }
            )
        )
        r.set_note(note, vel)
        r.trigger()
        if (
            r.device == "dn2"
        ):  # the trig edge block is silent; note_on runs in the next one
            r.block("friendly")

    def step(self, blocks, params=None):
        """Change parameters (if any), then render `blocks` blocks of the running note."""
        r = self.rig
        if params:
            r.set_params(self.words(params))
        left, right = [], []
        for _ in range(blocks):
            b = r.block("friendly")
            assert b.returned and b.faults == 0 and b.context_bad == []
            assert self.count() == 0
            left += b.samples
            if r.device == "dt2":
                right += r.odd_block()
        return np.array(left), np.array(right)

    def play(self, note=60, blocks=8, params=None, vel=100):
        self.start(note, params, vel)
        return self.step(blocks)


FADE_BLOCKS = 4  # src/voice/shot_fade.h
FADE_STEP = np.uint32(0x3B4F1AA0).view(np.float32)  # G / 128
ONE_31ST = np.uint32(0x3D042108).view(np.float32)
END_AHEAD = 3  # src/voice/peer/ending.h


def play_of(value):
    """The mode a PLAY value (the word's units) plays (src/shot_play.h)."""
    if value >= 7:
        return 7
    return value if value == 6 or value <= 3 else 3


def turn(asked, playing, done, ending, fading):
    """(the mode that plays, 1 when the reading of the last block is left): src/voice/peer/turn.h."""
    if ending or (asked != playing and not done and fading):
        return playing, 0
    return asked, int(asked != playing and not done)


def ends(reverse, index, lo, hi, last, travel):
    """A marker ends a one-shot: src/voice/peer/ending.h."""
    return not lo <= index < hi or (
        not reverse and hi < last and index + travel + END_AHEAD >= hi
    )


class Markers:
    """The markers in force of a loop: <dk/peer/loop_markers_in_force.h>."""

    def __init__(self):
        self.first = self.end = self.at = 0
        self.jump = False

    def take(
        self, asked, index, mag, reverse, sounding=0, frames=0
    ):  # asked = (first, end, fade); returns the same
        first, end, fade = asked
        travel = (mag >> 11) + 1
        whole = not self.end or travel + 8 >= self.end - self.first
        gone_round = index > self.at if reverse else index < self.at
        self.at = index
        out = asked
        apart = (
            not whole and gone_round and (first + 2 > self.end or end < self.first + 2)
        )
        if not whole and not apart:
            lo, hi = self.first, self.end
            zone = max(sounding, fade)
            reach = travel + (travel >> 2) + 8
            if gone_round:
                lo, hi = (first, hi) if reverse else (lo, end)
            if reverse:
                if (gone_round or index - reach > lo + zone) and end >= lo + 2:
                    hi = end
            elif (gone_round or index + reach < hi - zone) and first + 2 <= hi:
                lo = first
            if hi >= lo + 2:
                beside = frames - hi if reverse else lo
                out = (lo, hi, min(fade, (hi - lo) // 2, beside))
        self.first, self.end = out[:2]
        self.jump = apart
        return out


def linear_block(plane, tail):
    """32 outputs of the linear reader from `tail` = [lo, hi, step, loop, pos], which moves on."""
    lo, hi, step, loop, pos = tail
    cursor = Cursor(lo, hi, pos // 65536, pos % 65536, step, 2 if loop else 0)
    both, cursor = stereo_linear_block([plane, plane], cursor)
    tail[4] = cursor.index * 65536 + cursor.fraction
    return both[0]


def crossfade(new, old, left):
    """`old` fading out under `new`, `left` of FADE_BLOCKS blocks to go (float32, as the voice mixes)."""
    first = (FADE_BLOCKS - left) * 32 + 1
    weight = (np.arange(first, first + 32) / 128).astype(np.float32)
    old = np.asarray(old, np.float32)
    return (np.asarray(new, np.float32) - old) * weight + old


def mode_of(reverse, loop):
    """The PLAY mode of the model's direction and looping."""
    return (1 if loop else 0) if reverse else (2 if loop else 3)


def model(
    plane,
    start,
    end,
    rate,
    reverse,
    blocks,
    schedule=None,
    loop=False,
    moved=None,
):
    """The voice's output for one plane: the SDK reader's model (tests/support/fine_reader_ref.py: exact frames at the original
    pitch, else the fine way) over the range that holds in each block, a zero tail after the end.
    Every block is multiplied by the stock gain G; the block in which the cursor passes the end by the running float32 gain G - k * G / 31.
    When looping, a cursor behind the region (below it forward, above it in reverse) plays on into it, unless the block can reach the far end.
    A turn goes by `turn` and the end of a one-shot by `ends`; while a short fade runs, a loop keeps its markers in force.
    `schedule` maps a block index to the (reverse, start, end), with loop after it and then the rate's magnitude when it
    changes, in frames that hold from that block on; the cursor continues. A one-shot's `start` is the one of note-on. In a loop moved markers are taken as `Markers` says. A change of
    direction or of looping fades the old reading out over FADE_BLOCKS blocks under the new one. A one-shot that a marker ends (the cursor
    outside, or END come down to it) reads on over the whole sample and fades to its end over FADE_BLOCKS blocks. The range is [0, end) forward and [start, end) in reverse and when looping. A cursor outside it renders the block over
    the whole sample and ends the voice; when looping it moves into the region (START forward, END - 1 in reverse) instead, by the
    same short fade of the old reading.
    `moved` (a list) collects the frames of output at which a looping cursor was moved: by the region length, or into the region at a block's start.
    A looping cursor wraps by the region length (once; still outside: the voice ends); a forward cursor at END - 1 interpolates toward START."""
    out = np.zeros(32 * blocks, dtype=np.float32)
    ramps = {}  # block: (gain, step) where it is not (G, 0)
    markers = Markers()
    tail, tail_left, ends_left, prime = None, 0, 0, False
    read = None  # the last block's (lo, hi, step, loop)
    state = fine_reader_ref.State()
    mag = abs(rate)
    pos = (end - 1 if reverse else start) * 65536
    done = start >= end
    if done:
        ramps[0] = (STOCK_GAIN, STOCK_STEP)
    last_lo, last_hi = start, end  # the range of the block before
    asked = (reverse, loop)
    for blk in range(blocks):
        if schedule and blk in schedule:
            turned_to, start, end, *rest = schedule[blk]
            asked = (turned_to, bool(rest and rest[0]))
            mag = rest[1] if len(rest) > 1 else mag
        mode, leaves = turn(
            mode_of(*asked), mode_of(reverse, loop), done, ends_left, tail_left
        )
        reverse, loop = mode <= 1, mode in (1, 2)
        if leaves:
            if read:
                tail, tail_left = [*read, pos], FADE_BLOCKS
                state = fine_reader_ref.State()
            markers = Markers()
        if done:
            continue
        step = -mag if reverse else mag
        lo, hi = (start, end) if reverse or loop else (0, end)
        travel = (mag >> 11) + 1
        if loop:
            held = tail_left and markers.end
            want = (markers.first, markers.end) if held else (start, end)
            lo, hi, _ = markers.take(
                (*want, 0), pos // 65536, mag, reverse, frames=len(plane)
            )
            if markers.jump:
                if read and not tail_left:
                    tail, tail_left = [*read, pos], FADE_BLOCKS
                    state = fine_reader_ref.State()
                pos = (hi - 1 if reverse else lo) * 65536 + pos % 65536
        if ends_left:
            lo, hi = 0, len(plane)
        elif loop:
            travel = (mag >> 11) + 1
            index = pos // 65536
            behind, ahead = fine_reader_ref.FRAMES_BEHIND, fine_reader_ref.FRAMES_AHEAD
            if not reverse:
                near = lo + behind if lo > last_lo else lo
                if index < near and index + travel + 1 < hi:
                    lo = max(index - behind, 0)
            else:
                near = hi - ahead if hi < last_hi else hi
                if index >= near and index - travel >= lo:
                    hi = min(index + 1 + ahead, len(plane))
        forced = loop and not ends_left and not lo <= pos // 65536 < hi
        if not (loop or ends_left) and ends(
            reverse, pos // 65536, lo, hi, last_hi, travel
        ):
            ends_left = FADE_BLOCKS
            lo, hi = 0, len(plane)
        if forced and loop and lo < hi:
            if moved is not None:
                moved.append(blk * 32)
            if read and not tail_left:
                tail, tail_left = [*read, pos], FADE_BLOCKS
                state = fine_reader_ref.State()
            pos = (hi - 1 if reverse else lo) * 65536 + pos % 65536
            forced = False
        elif forced:
            lo, hi = 0, len(plane)
        last_lo, last_hi = lo, hi
        read = (lo, hi, step, loop and not forced)
        cursor = Cursor(
            lo,
            hi,
            pos // 65536,
            pos % 65536,
            step,
            2 if loop and not forced else 0,
        )
        if tail_left:  # both readings the direct way while one fades out
            both, _ = stereo_linear_block([plane, plane], cursor)
        else:
            if prime:  # the block after a fade: direct, and the history
                state.mode = fine_reader_ref.DIRECT
            both, _, state = fine_reader_ref.block([plane, plane], cursor, state)
            if prime and state.mode == fine_reader_ref.WARMED:
                state.mode = fine_reader_ref.ON
            prime = False
        mixed = both[0]
        if tail_left:
            mixed = crossfade(mixed, linear_block(plane, tail), tail_left)
            tail_left -= 1
            prime = not tail_left
        out[blk * 32 : blk * 32 + 32] = mixed
        for n in range(blk * 32, blk * 32 + 32):
            if not lo <= pos // 65536 < hi:
                done = True
                break
            pos += step
            if not lo * 65536 <= pos < hi * 65536:
                if loop and hi - lo >= 2 and not forced:
                    if moved is not None:
                        moved.append(n + 1)
                    pos += (
                        -(hi - lo) * 65536 if pos >= hi * 65536 else (hi - lo) * 65536
                    )
                if not lo * 65536 <= pos < hi * 65536:
                    done = True
        if forced:
            done = True
        if ends_left:
            gain = np.float32(np.float32(np.float32(ends_left) * STOCK_GAIN) * 0.25)
            ramps[blk] = (gain, np.float32(gain * ONE_31ST) if done else FADE_STEP)
            ends_left -= 1
            done = done or not ends_left
        elif done:
            ramps[blk] = (STOCK_GAIN, STOCK_STEP)
    for b in range(blocks):
        gain, step = ramps.get(b, (STOCK_GAIN, np.float32(0)))
        for k in range(32):
            out[b * 32 + k] = np.float32(out[b * 32 + k] * gain)
            gain = np.float32(gain - step)
    return out


def frames_of(word, frames):
    f = np.float32(np.float32(word) * np.float32(frames)) * np.float32(1 / 32512)
    return min(int(np.rint(f)), frames)


def region(start_word, end_word, frames):
    """The frames a note plays (src/shot_piece.h). An END at or before START gives the piece between them, never shorter than the frames of the knobs'
    closest gap of 16 words (at least 2, at most the sample), moved back at the end of the sample."""
    start, end = frames_of(start_word, frames), frames_of(end_word, frames)
    if end <= start + 1:
        least = min(max(frames_of(16, frames), 2), frames)
        start, end = min(start, end), max(start, end)
        if end - start < least:
            end = min(start + least, frames)
            start = end - least
    return start, end


def expected_rate(note, pitch_word, src_rate=RATE_HZ, reverse=False):
    x = ((note - 60) + (pitch_word - 0x4000) * 3 / 2048) / 12
    r = round(src_rate / 48000 * 2**x * 65536)
    r = min(max(r, 1), 1 << 22)
    return -r if reverse else r


def check(s, note=60, blocks=8, **params):
    p = {
        "start": 0,
        "end": 0x7F00,
        "play": FWD,
        "pitch": 0x4000,
        **params,
    }
    got_l, got_r = s.play(note, blocks, params)
    reverse = p["play"] >> 8 <= 1
    loop = p["play"] >> 8 in (1, 2)
    start, end = region(p["start"], p["end"], s.frames)
    cur = s.cursor()
    rate = cur[4] - (1 << 32) if cur[4] >= 1 << 31 else cur[4]
    want = expected_rate(note, p["pitch"], s.src_rate, reverse)
    assert abs(rate - want) <= max(2, abs(want) >> 17), (
        rate,
        want,
    )  # the device's exp2 is a polynomial
    mag = abs(rate)
    step = -mag if reverse else mag
    wl = model(s.left, start, end, step, reverse, blocks, loop=loop)
    wr = model(s.right, start, end, step, reverse, blocks, loop=loop)
    return got_l, got_r, wl, wr, (start, end, rate)


def word_of(frame):
    """A parameter word that maps to `frame` of the 200-frame sample."""
    w = int(np.ceil(frame * 32512 / FRAMES))
    assert frames_of(w, FRAMES) == frame
    return w


def sine_plane(frames, period):
    return np.rint(16000 * np.sin(2 * np.pi * np.arange(frames) / period)).astype(
        np.int16
    )
