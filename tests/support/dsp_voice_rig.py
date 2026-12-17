"""The core/dsp-voice test rig: stand-in addresses, `Rig` and `stops_at`."""

import random
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

from tools.patchkit import pk_sharc  # noqa: E402

CORE = ROOT / "runtime" / "platform" / "dsp-voice" / "src" / "dsp" / "dsp-voice.s"
DISPATCH = (
    ROOT / "services" / "machines" / "dks" / "dsp" / "dispatch-dt2.s"
)  # the code behind the stubs of CORE: the machines service carries it
# a sine routine of the raw (no contract) form
SINE = ROOT / "tests" / "support" / "raw_sine.s"
CORE_BASE, SINE_BASE = 0xB90000, 0xB92000
STOCK_BP = 0xB9F000  # stands in for the stock renderer's second instruction
RETURN_SW = 0xB9F100  # the caller's return point
UNPACK_BP = 0xB9F010  # stands in for the stock per-track unpack (dsp.voice.fn.track_unpack), where _dv_unpack continues
BLOCK_BP = 0xB9F0C0  # stands in for the tail of the block hook (the displaced instruction and the rest of the frame consumer)
# byte addresses of the stand-ins (L2), one 4 KiB page each
TYPE_CACHE, FRAME, RECORDS, OUT, TABLE, STATE, STACK, DIAG = (
    0x20091000,
    0x20092000,
    0x20093000,
    0x20098000,
    0x2009A000,
    0x2009B000,
    0x2009C000,
    0x2009D000,
)
PARAM_REC = 0x2506EC  # DT2 1.17 param record base (the stock literal; the rig keeps the stock address)
AMP_REC = 0x2009E000  # stands in for the stock amp envelope's records
SV_L4 = DIAG + 0x100  # the wrapper's data symbols (the build places them in free L2)
SV3, SV5, BCW, REC_PTRS = DIAG + 0x104, DIAG + 0x108, DIAG + 0x10C, DIAG + 0x110
STEP_WORD = (
    DIAG + 0x120
)  # a stand-in for the module step word `_dk_step` (core/dsp-link's); its address is `_dv_rec[2]`
MASK = (
    DIAG + 0x11C
)  # `_dv_mask`: the registered types, built by the block hook (`_dv_block`) from the table
ACTIVE = (
    DIAG + 0x13C
)  # `_dv_active`: the voices that take the full path, built by the block hook with the mask
BLOCK_SAVE = DIAG + 0x150  # `_dv_bs`: the block hook's saved I4, L4, R3, R5
SV_M13, SV_M13U, SV_I12U = (
    DIAG + 0x130,
    DIAG + 0x134,
    DIAG + 0x138,
)  # the registers the stubs pin (dk_stub.inc)
SLOTS = DIAG + 0x780  # `_dl_slots`: the 16 slot words of core/dsp-link
SLOT_WORDS = 16
GUARD = DIAG + 0x200  # the guard's scalars and arrays (_dv_g, 128 bytes)
RELEASE = (
    DIAG + 0x800
)  # the release bytes (dsp.voice.value.release_latch): byte v is 1 for about a block after voice v's note-off
# the contract adapter's data (`_dv_in` 28 bytes, `_dv_params` 32, `_dv_blk` 64, `_dv_c` 64, `_dv_st` 64, `_dv_call_params` 32, `_dv_trig_params` 512, `_dv_gate` 64): zero, and not used by a row of the old form
ADAPTER = {
    "_dv_in": DIAG + 0x300,
    "_dv_params": DIAG + 0x320,
    "_dv_blk": DIAG + 0x360,
    "_dv_c": DIAG + 0x3A0,
    "_dv_slots": DIAG + 0x3E0,
    "_dv_st": DIAG
    + 0x400,  # 16 words: the per-track stereo flag (machine contract 1.2)
    "_dv_call_params": DIAG + 0x440,  # 8 words: the merged callback words
    "_dv_trig_params": DIAG
    + 0x500,  # 128 words (512 bytes): per voice/slot latch snapshots
    "_dv_gate": DIAG + 0x700,  # 16 words: the per-track gate (machine contract 1.6)
}
ROW = 24  # words of a registry row: type, pc, the ranges of knobs 0 to 7, the guard fields, the contract fields (words 16 to 19)
RING_A, RING_B = (
    0x200A0000,
    0x200A2000,
)  # stand-ins for the two reply records (the breadcrumbs are written into both)
REC = 0x1D8
TYPE = 8


def nw(byte: int) -> int:
    return byte // 4


def core_externs() -> dict[str, int]:
    return {
        "_fw_type_cache": TYPE_CACHE,
        "_fw_render_next": STOCK_BP,
        "_fw_frame": FRAME,
        "_fw_param_rec": PARAM_REC,
        "_fw_amp_rec": AMP_REC,
        "_fw_release_latch": RELEASE,
        "_fw_unpack": UNPACK_BP,
        "_dv_blk_back": BLOCK_BP,
        "_dv_bs": BLOCK_SAVE,
        "_dv_table": TABLE,
        "_dv_diag": DIAG,
        "_dv_sv_l4": SV_L4,
        "_dv_sv3": SV3,
        "_dv_sv5": SV5,
        "_dv_bcw": BCW,
        "_dv_sv_m13": SV_M13,
        "_dv_sv_m13u": SV_M13U,
        "_dv_sv_i12u": SV_I12U,
        "_dl_slots": SLOTS,
        "_dv_rec": REC_PTRS,
        "_dv_mask": MASK,
        "_dv_active": ACTIVE,
        "_dv_g": GUARD,
        **ADAPTER,
    }


# What the frame consumer holds at the block hook: R4, R8, R12 are dead there (the three loads after the site), the rest is the firmware's, here hostile values.
BLOCK_REGS = {
    **{f"R{n}": 0x7000 + n for n in (0, 1, 2, 3, 5, 6, 7, 9, 10, 11, 13, 14, 15)},
    "I0": 0x20000010,
    "I1": 0x20000020,
    "I2": 0x20000030,
    "I3": 0x20000040,
    "I4": 0x20000050,
    "I5": 0x20000060,
    "L4": 0x30,
    "M1": 11,
    "M2": 12,
    "M3": 13,
    "M5": 0,
    "M6": 1,
    "M7": -1,
    "M8": 5,
    "MODE1": 0x1011800,  # the startup MODE1 (SIMD off, as at the site)
    "ASTATX": 0x5A5A5A5A,
}

# The flags the block hook may change: it compares and shifts, and the flags are dead at the site (the arithmetic, multiplier and shifter conditions,
# bits 0-13, and the compare accumulator, bits 24-31). The rest of ASTAT (the bit test flag and the flag pins) is kept, as is MODE1.
ASTAT_DEAD = 0xFF003FFF


def check_block_hook_state(given: dict, res: dict) -> None:
    """The block hook leaves ASTAT (but its dead flags), MODE1 and the depths of the call, PC, loop and status stacks as it found them."""
    got = res["regs"]
    for name, mask in (("ASTATX", ~ASTAT_DEAD & 0xFFFFFFFF), ("MODE1", 0xFFFFFFFF)):
        assert (got[name] ^ given[name]) & mask == 0, (
            f"block hook changed {name}: {given[name]:#x} -> {got[name]:#x} (checked bits {mask:#x})"
        )
    stacks = res["stacks"]
    assert stacks["in"] == stacks["out"], (
        f"block hook changed the stack depths [call, pc, loop, status]: {stacks['in']} -> {stacks['out']}"
    )


# The context registers. The firmware restores M5, M6, M13, M15, the L registers and MODE1 per DSP context (finding 45), so
# the values at the hook are the context's, not constants: the rig draws them (never the "friendly" 0 / 1 / 0 / -1) and the
# wrapper must not depend on them. M7 = -1 and M14 = 1 stay: the stock epilogue itself (the pop of the return address and
# `JUMP (M14, I12)`) and every stack operation of the caller use them, so they hold in any context where the stock renderer
# works.
FRIENDLY = {
    "M5": 0,
    "M6": 1,
    "M7": -1,
    "M13": 0,
    "M14": 1,
    "M15": -1,
    "L0": 0,
    "L1": 0,
    "L2": 0,
    "L3": 0,
    "L4": 0,
    "L5": 0,
    "MODE1": 0x1011800,
}
M6_HOSTILE = (0x1B8, 4, 0, -1)
M13_HOSTILE = (4, -2, 0x10)
ROUND_BITS = 0x1011800  # the startup MODE1: IRPTEN, NESTM, RND32, CBUFEN
MODE1_CHOICES = (
    ROUND_BITS,
    ROUND_BITS | 0x8000,  # TRUNCATE
    ROUND_BITS | 0x2000,  # ALUSAT
    ROUND_BITS & ~0x10000,  # RND32 clear
    ROUND_BITS | 0x8000 | 0x2000,
)
CONTEXT_REGS = (
    "M5",
    "M6",
    "M7",
    "M13",
    "M14",
    "M15",
    "L0",
    "L1",
    "L2",
    "L3",
    "L4",
    "L5",
    "MODE1",
)


def draw_context(rng: random.Random) -> dict[str, int]:
    """One context as the firmware could leave it: every pinned register hostile with some probability."""
    pick = rng.choice
    ctx = dict(FRIENDLY)
    ctx["M5"] = pick((0, 4, 0x1B8, -2, 0x10, 7))
    ctx["M6"] = pick((1, *M6_HOSTILE, -2, 7))
    ctx["M13"] = pick((0, *M13_HOSTILE, 0x1B8))
    ctx["M15"] = pick((-1, 0, 4, 3))
    for n in range(6):
        ctx[f"L{n}"] = pick((0, 0, 5, 33, 0x1FD))
    ctx["MODE1"] = pick(MODE1_CHOICES)
    return ctx


class Rig:
    def __init__(
        self, seed: int = 0xD1617, defines: frozenset[str] = frozenset()
    ) -> None:
        self.ctx_rng = random.Random(seed)
        self.last_ctx: dict[str, int] = {}
        # `defines`: the build options of the wrapper (`#ifdef`, tools/patchkit/pk_sharc.py), e.g. DV_BISECT_C2
        dirs = [*pk_sharc.sharc_include_dirs(CORE.parents[2]), CORE.parent]

        def obj(path: Path) -> pk_sharc.SharcObject:
            return pk_sharc.assemble(
                pk_sharc.expand_includes(
                    pk_sharc.apply_conditionals(path.read_text(), defines), dirs
                )
            )

        self.core = obj(CORE)  # the stubs
        self.dispatch = obj(
            DISPATCH
        )  # follows the stubs, rounded up to 0x100 short words
        dispatch_base = CORE_BASE + ((len(self.core.section) // 2 + 0xFF) & ~0xFF)
        self.sine = pk_sharc.assemble(SINE.read_text())
        self.sine_linked = None
        own = {n: CORE_BASE + off for n, (off, _g) in self.core.symbols.items()}
        own.update(
            {n: dispatch_base + off for n, (off, _g) in self.dispatch.symbols.items()}
        )
        ext_core = {**core_externs(), **own}
        self.core_linked = pk_sharc.link(self.core, CORE_BASE, ext_core)
        self.dispatch_linked = pk_sharc.link(self.dispatch, dispatch_base, ext_core)
        core_syms = own
        ext_sine = {
            "_dv_exp2": core_syms["_dv_exp2"],
            "_dv_frame_hw": core_syms["_dv_frame_hw"],
            "_sv_state": STATE,
        }
        self.sine_linked = pk_sharc.link(self.sine, SINE_BASE, ext_sine)
        self.render_pc = self.sine_linked.symbols["_sv_render"]
        self.entry = "_dv_entry"
        self.dm: dict[int, int] = {}
        self.core_syms = core_syms
        self.reset()

    def reset(self) -> None:
        self.dm = {}
        for k in range(17 * ROW):
            self.dm[nw(TABLE) + k] = 0
        for k in range(32):
            self.dm[nw(STATE) + k] = 0
        for k in range(8):
            self.dm[nw(TYPE_CACHE) + k] = 0
        for k in range(256):
            self.dm[nw(FRAME) + k] = 0
        for k in range(32 * 32):
            self.dm[nw(OUT) + k] = (
                0  # the voice buffers hold the last block (a routine that writes none leaves them)
            )
        for k in range(32 * REC // 4):
            self.dm[nw(RECORDS) + k] = 0
        for k in range(SLOT_WORDS):
            self.dm[nw(SLOTS) + k] = 0
        self.set_slot(
            0, self.core_syms["_dv_run"]
        )  # what the machines service installs
        self.set_slot(1, self.core_syms["_dv_unpack_run"])
        self.dm[nw(TABLE)] = TYPE
        self.dm[nw(TABLE) + 1] = self.render_pc
        for k in range(3):
            self.dm[nw(REC_PTRS) + k] = (
                0  # no reply records yet (core/dsp-link has not run): the breadcrumbs stay in _dv_diag
            )
        for k in range(32):
            self.dm[nw(DIAG) + k] = 0
        for k in range(32):
            self.dm[nw(GUARD) + k] = 0
        for k in range(16):
            self.dm[nw(ADAPTER["_dv_st"]) + k] = (
                0  # no track has written R (machine contract 1.2)
            )
        for k, w in enumerate((1, 2, 4, 5, 255, 255, 255, 255)):
            self.dm[nw(ADAPTER["_dv_slots"]) + k] = (
                w  # the Digitakt II's knob positions of the parameters (ADM_PARAM_SLOT*)
            )

    def set_slot(self, index: int, pc: int) -> None:
        """Slot `index` of core/dsp-link's slot block (0: the stub takes the stock path)."""
        self.dm[nw(SLOTS) + index] = pc

    def table_mask(self) -> int:
        """The mask voice 0 builds from the rows now in the table (type t sets bit t, 31 or more bit 31; free rows 0xffffffff and the
        zero row's end are not types)."""
        mask = 0
        for row in range(17):
            t = self.dm.get(nw(TABLE) + row * ROW, 0)
            if t == 0:
                break
            if t != 0xFFFFFFFF:
                mask |= 1 << min(t, 31)
        return mask

    def set_rings(self) -> None:
        """The two reply records core/dsp-link's block tail would have registered."""
        self.dm[nw(REC_PTRS)] = RING_A
        self.dm[nw(REC_PTRS) + 1] = RING_B
        self.dm[nw(REC_PTRS) + 2] = STEP_WORD

    def hw(self, k: int, v: int) -> None:
        word = nw(FRAME) + k // 2
        cur = self.dm.get(word, 0)
        sh = 16 * (k % 2)
        self.dm[word] = (cur & ~(0xFFFF << sh) & 0xFFFFFFFF) | ((v & 0xFFFF) << sh)

    def set_type(self, track: int, t: int) -> None:
        word = nw(TYPE_CACHE) + track // 2
        cur = self.dm.get(word, 0)
        sh = 16 * (track % 2)
        self.dm[word] = (cur & ~(0xFFFF << sh)) | (t << sh)

    def set_note(
        self, track: int, note: float, tune: float = 64.0, vel: int = 100
    ) -> None:
        self.hw(1 + track, int(note * 256))
        self.hw(0x6D + 0x30 * track, int(tune * 256))
        self.hw(0x1A + track, vel << 8)

    def rec_word(self, v: int, off: int, value: int) -> None:
        self.dm[nw(RECORDS + v * REC + off)] = value

    def block_start(self, regs: dict | None = None) -> dict:
        """The block hook `_dv_block` as the frame consumer runs it before the voice loop (R4, R8, R12 are dead there, every other register
        is hostile); `out["mask"][0]` and `out["active"][0]` are the words it built, `out["regs"]` the registers it left."""
        out = pk_sharc.run_call(
            self.core_linked,
            "_dv_block",
            regs={**BLOCK_REGS, **(regs or {})},
            dm_words=dict(self.dm),
            reads={"mask": (nw(MASK), 1), "active": (nw(ACTIVE), 1)},
            return_sw=RETURN_SW,
            others=(self.dispatch_linked, self.sine_linked),
            read_regs=tuple(BLOCK_REGS),
            extra_breaks=(BLOCK_BP,),
        )
        out["in"] = {**BLOCK_REGS, **(regs or {})}
        check_block_hook_state(out["in"], out)
        return out

    def call(
        self,
        v: int,
        regs: dict | None = None,
        extra_reads: dict | None = None,
        max_steps: int = 20000,
        ctx: dict | str | None = None,
        breaks: tuple[int, ...] = (),
        mask: int | None = None,
        active: int | None = None,
    ) -> dict:
        """One call the way the engine makes it, after the block hook (`_dv_block`) has run on the table and the type words as the
        frame consumer's hook does before the voice loop. `ctx` is the context registers: None draws a new hostile context from
        the rig's seed, "friendly" the constants the old rig assumed, a dict is taken as given (missing names friendly). `mask` and
        `active` overwrite `_dv_mask` and `_dv_active` after the block hook's build (None: the real words)."""
        if ctx is None:
            ctx = draw_context(self.ctx_rng)
        elif ctx == "friendly":
            ctx = dict(FRIENDLY)
        else:
            ctx = {**FRIENDLY, **ctx}
        self.last_ctx = dict(ctx)
        built = self.block_start()
        self.dm[nw(MASK)] = built["mask"][0] if mask is None else mask
        self.dm[nw(ACTIVE)] = built["active"][0] if active is None else active
        r4 = RECORDS + v * REC
        r8 = OUT + v * 0x80
        saved = {f"R{n}": 0x7000 + n for n in (3, 5, 6, 7, 9, 10, 11, 13, 15)}
        saved.update(
            {
                "I0": 0x20000010,
                "I1": 0x20000020,
                "I2": 0x20000030,
                "I3": 0x20000040,
                "I5": 0x20000050,
            }
        )
        saved.update(
            {"M1": 11, "M2": 12, "M3": 13, "I8": 0x20000080, "I9": 0x20000090, "M8": 5}
        )
        r = {
            "R4": r4,
            "R8": r8,
            "R12": 32,
            "R14": 32 - v,
            **ctx,
            "I6": STACK,
            "I7": STACK,
            **saved,
            **(regs or {}),
        }
        self.dm[nw(STACK) - 1] = (
            RETURN_SW - 1
        )  # the return address the CJUMP pushed: [I6 - 1]
        self.dm[nw(STACK)] = 0x20000FF0  # the caller's frame pointer: [I6]
        reads = {"out": (nw(OUT + v * 0x80), 32), "table": (nw(TABLE), 4)}
        reads.update(extra_reads or {})
        out = pk_sharc.run_call(
            self.core_linked,
            self.entry,
            regs=r,
            dm_words=dict(self.dm),
            reads=reads,
            return_sw=RETURN_SW,
            others=(self.dispatch_linked, self.sine_linked),
            read_regs=(
                "I6",
                "I7",
                "I4",
                *CONTEXT_REGS,
                "I8",
                "I9",
                "M8",
                "R3",
                "R5",
                "R15",
                "I0",
                "I5",
                "M1",
                "M3",
            ),
            max_steps=max_steps,
            extra_breaks=(STOCK_BP, *breaks),
        )
        out["in"] = r
        return out


def unpack(rig: "Rig", track: int, mask: int | None = None) -> dict:
    """The frame consumer's call of the per-track unpack (R12 = track, R8 = its even voice), hooked by `_dv_unpack`; `out["lev"]` is knob 7's
    frame word after it (byte 0xec + 0x60 t)."""
    rig.dm[nw(MASK)] = rig.table_mask() if mask is None else mask
    lev = nw(FRAME + 0xEC + 0x60 * track)
    return pk_sharc.run_call(
        rig.core_linked,
        "_dv_unpack",
        regs={**FRIENDLY, "R12": track, "R8": 2 * track, "I6": STACK, "I7": STACK},
        dm_words=dict(rig.dm),
        reads={"lev": (lev, 1)},
        return_sw=RETURN_SW,
        others=(rig.dispatch_linked, rig.sine_linked),
        extra_breaks=(UNPACK_BP,),
    )


def stops_at(out: dict, sw: int) -> bool:
    return out["halt"]["reason"] == "breakpoint" and out["final_pc_sw"] == sw
