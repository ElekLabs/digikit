"""Writes the DSP of the three groovebox synth machines from one engine (gen/engine.s.in):

  freesynth  src/dsp/freesynth.s   the engine's own sixteen types, TYPE WAVE EDIT1 EDIT2 GLIDE LEVEL
  nusynth    src/dsp/nusynth.s     OSC PITCH EDIT GLIDE IFX IEDT: 55 synthesis types, audio in, the track's sample slot (looped)
  nusample   src/dsp/nusample.s    OSC PITCH EDIT GLIDE IFX IEDT: 16 analog types, audio in, the track's sample slot (one-shot)

Nusynth and nusample translate OSC and EDIT to the engine's TYPE, WAVE, EDIT1 and EDIT2 through a table (_fs_xlt, six words a row:
engine type, wave, EDIT1 = a1 + b1 EDIT clamped to 0 .. 1, EDIT2 = a2 + b2 EDIT clamped to 0 .. 127). Their PITCH (1 .. 127, 64 is
none) adds one semitone a step; their level is the track's LEV.

Run from the repository root: python3 modules/machine/alexdorfler/freesynth/gen/gen.py
"""
import math
import os
import re
import struct

HERE = os.path.dirname(os.path.abspath(__file__))
MODULES = os.path.normpath(os.path.join(HERE, "..", ".."))


def fx(x):
    return "0x%08x" % struct.unpack("<I", struct.pack("<f", float(x)))[0]


# chords: semitones of voices 2..4 above the root (255 = no fourth voice), EDIT1 / 8 picks one
CHORDS = [
    ("Major", 4, 7, 255), ("6th", 4, 7, 9), ("7th", 4, 7, 10), ("M7", 4, 7, 11), ("m7(b5)a", 4, 6, 10),
    ("minor", 3, 7, 255), ("m6", 3, 7, 9), ("m7", 3, 7, 10), ("mMaj7", 3, 7, 11), ("dim", 3, 6, 255),
    ("dim7", 3, 6, 9), ("m7(b5)", 3, 6, 10), ("aug", 4, 8, 255), ("aug7", 4, 8, 10), ("sus4", 5, 7, 255),
    ("sus7", 5, 7, 10),
]

# the engine's types, in its TYPE order; 16 (pcm) is reached only through a table
TYPES = ["wform", "dual", "chord", "unison", "ring", "sync", "vpm", "ws", "cross", "add", "formant", "comb",
         "noise", "pcmcomb", "audioin", "pcmws", "pcm"]
T = {n: i for i, n in enumerate(TYPES)}
W = {"SAW": 0, "SQU": 1, "SQUARE": 1, "PULSE": 1, "TRI": 2, "TRIANGLE": 2, "SINE": 3}


def pair(a, b):  # the pair types' WAVE: oscillator 1 (Saw Squ Tri Sin) x oscillator 2 (Saw Squ Tri Sin Noise)
    return 5 * a + b


def harm(r):  # the EDIT2 raw value of a harmonic ratio r (0.25 .. 32 is 2^(-2 + 7 v / 127))
    return 127 * (2 + math.log2(r)) / 7


def row(name, typ, wave=0, e1=(0.0, 0.0), e2=(64.0, 0.0)):
    """e1, e2: (value at EDIT 0, change from EDIT 0 to EDIT 127)."""
    return (name, T[typ], wave, e1[0], e1[1] / 127, e2[0], e2[1] / 127)


# Not measured on an original: what EDIT does on each type is read from the type's name and the manual's "adjusts the style of the sound"
# (see the module READMEs, "Not measured yet").
def synth_rows(names):
    out = []
    for n in names:
        base = n.split("-")[-1].split(" ")[0]
        w = W.get(base, 0)
        if n in ("SAW", "PULSE", "TRIANGLE", "SINE"):
            out.append(row(n, "wform", W[n], e1=(0.0, 0.9 if n == "PULSE" else 1.0)))
        elif n == "BOOST-SAW":
            out.append(row(n, "dual", pair(0, 0), e1=(0.5, 0.0), e2=(64.0, 6.0)))
        elif n.startswith("DUAL-"):
            out.append(row(n, "dual", pair(w, w), e1=(0.5, 0.0), e2=(64.0, 6.0)))
        elif n.startswith("OCT-"):
            out.append(row(n, "dual", pair(w, w), e1=(0.0, 1.0), e2=(111.0, 0.0)))
        elif n.startswith("UNI-"):
            out.append(row(n, "unison", 4 * w + 1, e1=(0.0, 1.0)))  # four voices (not measured on an original)
        elif n.startswith("SYNC-"):
            out.append(row(n, "sync", w, e2=(0.0, 127.0)))
        elif n.startswith("CHIP-TRI"):
            out.append(row(n, "wform", 2, e1=(0.0, 1.0 if n.endswith("2") else 0.5)))
        elif n == "CHIP-PULSE":
            out.append(row(n, "wform", 1, e1=(0.0, 0.75)))
        elif n == "CHIP-NOISE":
            out.append(row(n, "noise", 0, e1=(0.3, 0.7)))
        elif n.startswith("RING-"):
            out.append(row(n, "ring", pair(w, 3), e1=(1.0, 0.0), e2=(64.0, 63.0)))
        elif n.startswith("X-"):
            two = n.endswith("2")
            out.append(row(n, "cross", pair(w, w if two else 3), e1=(0.0, 1.0), e2=(111.0 if two else 64.0, 0.0)))
        elif n.startswith("VPM-SINE"):
            r = int(n[-1])
            out.append(row(n, "vpm", 3, e1=(0.0, 1.0), e2=(harm(r), 0.0)))
        elif n.startswith("VPM-"):
            out.append(row(n, "vpm", w, e1=(0.0, 1.0), e2=(harm(1), 0.0)))
        elif n.startswith("SYN-SINE"):
            k = int(n[-1])
            out.append(row(n, "add", 3, e1=(0.0, 1.0), e2=(harm(k + 1), 0.0)))
        elif n == "HPF NOISE":
            out.append(row(n, "noise", 0, e2=(64.0, 63.0)))
        elif n == "LPF NOISE":
            out.append(row(n, "noise", 0, e2=(64.0, -63.0)))
        elif n == "LOFI NOISE":
            out.append(row(n, "noise", 0, e1=(0.0, 1.0)))
        elif n in ("RES NOISE", "REZ NOISE"):
            out.append(row(n, "noise", 0, e2=(64.0, 0.0)))
        else:
            raise SystemExit(f"no engine for {n}")
    return out


E2_SYNTH = ["SAW", "BOOST-SAW", "PULSE", "TRIANGLE", "SINE", "DUAL-SAW", "DUAL-SQU", "DUAL-TRI", "DUAL-SINE", "OCT-SAW", "OCT-SQU",
            "OCT-TRI", "OCT-SINE", "UNI-SAW", "UNI-SQU", "UNI-TRI", "UNI-SINE", "SYNC-SAW", "SYNC-SQU", "SYNC-TRI", "SYNC-SINE",
            "CHIP-TRI 1", "CHIP-TRI 2", "CHIP-PULSE", "CHIP-NOISE", "RING-SAW", "RING-SQU", "RING-TRI", "RING-SINE", "X-SAW 1",
            "X-SAW 2", "X-SQUARE 1", "X-SQUARE 2", "X-TRI 1", "X-TRI 2", "X-SINE 1", "X-SINE 2", "VPM-SAW", "VPM-SQUARE", "VPM-TRI",
            "VPM-SINE 1", "VPM-SINE 2", "VPM-SINE 3", "VPM-SINE 4", "SYN-SINE 1", "SYN-SINE 2", "SYN-SINE 3", "SYN-SINE 4",
            "SYN-SINE 5", "SYN-SINE 6", "SYN-SINE 7", "HPF NOISE", "LPF NOISE", "LOFI NOISE", "RES NOISE"]
E2S_ANALOG = ["SAW", "PULSE", "TRIANGLE", "SINE", "UNI-SAW", "UNI-SQU", "UNI-TRI", "UNI-SINE", "SYNC-SAW", "SYNC-SQU", "SYNC-TRI",
              "SYNC-SINE", "HPF NOISE", "LPF NOISE", "LOFI NOISE", "REZ NOISE"]

POOL = [row(f"POOL {i}", "pcm", i) for i in range(16)]
# one OSC for the sample the track's own sample slot selects (knob D of the stock SRC page; the stock-slot table of core/dsp-voice)
STOCK_SLOT = [row("SAMPLE", "pcm", 0)]
AUDIO_IN = [row("AUDIO IN", "audioin")]

TABLES = {
    "nusynth": synth_rows(E2_SYNTH) + AUDIO_IN + STOCK_SLOT,  # the original's PCM waves are factory samples: the project's pool plays them
    "nusample": synth_rows(E2S_ANALOG) + [row("AUDIO IN MN", "audioin"), row("AUDIO IN ST", "audioin")] + STOCK_SLOT,
}


def first_pool(rows):
    """The OSC of pool entry 0, or None for a table without pool entries."""
    return next((i for i, r in enumerate(rows) if r[1] == T["pcm"]), None)


def loop(name):
    return f"""_fs_r_{name}:
    LCNTR = DK_BLOCK, DO _fs_l_{name} UNTIL LCE;
        CALL _fs_b_{name};
        F4 = F4 * F9;
        NOP;
        NOP;
        NOP;
        NOP;
_fs_l_{name}: DM(I0, M6) = R4;
    JUMP _fs_store;
"""


def chord_select():
    out = ["    // the chord's packed intervals (voice 2 | voice 3 << 8 | voice 4 << 16) into R4"]
    for i, (nm, a, b, c) in enumerate(CHORDS):
        packed = a | (b << 8) | (c << 16)
        out.append(f"    R5 = {packed};                        // {nm}\n    R1 = {i};\n    COMP(R0, R1);\n    IF EQ R4 = PASS R5;")
    return "\n".join(out)


FREESYNTH = {
    "XLATE": "",
    "GLIDEW": "4",
    "PITCHOFF": "",
    "LEVEL": """    R1 = DM(5, I1);
    F1 = FLOAT R1;
    R2 = @f(1/32512);
    F1 = F1 * F2;""",
    "PCMLOOP": """    R0 = DM(49, I3);
    R1 = 2;
    R0 = R0 OR R1;
    DM(49, I3) = R0;                      // the loop option, set again for every block""",
    "PCMDIR": "",
    "NOTEHOOK": "",
    "POOLSLOT": """    R0 = DM(1, I1);
    R1 = 0;
    R0 = MAX(R0, R1);
    R0 = LSHIFT R0 BY -8;
    R1 = 15;
    R5 = MIN(R0, R1);""",
    "PCMSTART": "",
    "XLTDATA": "",
    "NPARAMS": "6",
    # the insert effect is Nusynth's and Nusample's only
    "IFXGO": "", "IFXCODE": "", "IFXHEAD": "", "IFXDATA": "", "IFXINC": "", "IFXEXT": "",
}


def oct30(hz):  # octaves above 30 Hz, the unit of the insert effect's cutoffs
    return math.log2(hz / 30)


def insert_effect():
    """The insert effect after the oscillator (gen/ifx.s.in): the hooks of the engine and the effect's tables."""
    vowels = [oct30(f) for v in ((730, 1090), (530, 1840), (270, 2290), (570, 840), (300, 870)) for f in v]
    slices = [1 / 4, 1 / 6, 1 / 8, 1 / 12, 1 / 16]
    return {
        "IFXGO": "_fs_render_end:\n    JUMP _ix_run;\n",
        "IFXCODE": open(os.path.join(HERE, "ifx.s.in")).read() + "\n",
        "IFXHEAD": """
    DM(57, I3) = R0;                      // for the insert effect: the block, IFX and its EDIT
    R0 = DM(4, I1);
    DM(58, I3) = R0;
    R0 = DM(5, I1);
    DM(59, I3) = R0;""",
        "IFXDATA": "// The insert effect: two formants a vowel (a e i o u) in octaves above 30 Hz, and the repeater's slices in quarter notes\n"
                   ".VAR _ix_vowels[10] = " + ", ".join(fx(v) for v in vowels) + ";\n"
                   ".VAR _ix_slices[5] = " + ", ".join(fx(v) for v in slices) + ";\n",
        "IFXINC": '#include "dsp/util/exp2.inc"\n#include "dsp/util/tan.inc"\n',
        "IFXEXT": ".EXTERN _dv_frame_hw;\n",
        "COMBW": "48",  # 16 unused, then the 28 words of the insert effect at word 80 (cleared at note-on)
        "IFXWORDS": "512",
        "NPARAMS": "6",
    }


# The modules that play their track's stock-slot entry instead of an own pool (no client slot, no table of their own).
STOCK = {"nusynth", "nusample"}


def nu(rows, oneshot, stock=False):
    n = len(rows)
    p0 = first_pool(rows)
    data = []
    for name, typ, wave, a1, b1, a2, b2 in rows:
        data += [str(typ), str(wave), fx(a1), fx(b1), fx(a2), fx(b2)]
    lines = ["// OSC -> the engine: type, wave, EDIT1 a + b EDIT, EDIT2 a + b EDIT (one row a type, in OSC order)"]
    for i, (name, *_r) in enumerate(rows):
        lines.append(f"//   {i:3d} {name}")
    lines.append(f".VAR _fs_xlt[{6 * n}] = " + ", ".join(data) + ";\n")
    d = dict(FREESYNTH)
    d.update({
        "XLATE": f"""    // ---- OSC and EDIT, translated to the engine's TYPE, WAVE, EDIT1 and EDIT2 through the table _fs_xlt (six words a row) ----
    R0 = DM(0, I1);
    R0 = LSHIFT R0 BY -8;
    R1 = {n - 1};
    R0 = MIN(R0, R1);
    R1 = R0 + R0;
    R1 = R1 + R0;
    R1 = R1 + R1;
    R2 = _fs_xlt;
    R2 = LSHIFT R2 BY -2;
    R1 = R1 + R2;
    I4 = R1;
    R0 = DM(2, I1);                       // EDIT
    F0 = FLOAT R0;
    R1 = @f(1/256);
    F0 = F0 * F1;                         // 0 .. 127
    R1 = DM(0, I4);
    DM(31, I3) = R1;
    R1 = DM(1, I4);
    DM(32, I3) = R1;
    R1 = DM(2, I4);
    R2 = DM(3, I4);
    F2 = F2 * F0;
    F1 = F1 + F2;
    F1 = MAX(F1, F7);
    F1 = MIN(F1, F11);
    DM(25, I3) = R1;
    R1 = DM(4, I4);
    R2 = DM(5, I4);
    F2 = F2 * F0;
    F1 = F1 + F2;
    F1 = MAX(F1, F7);
    R2 = @f(127.0);
    F1 = MIN(F1, F2);
    DM(26, I3) = R1;
""",
        "GLIDEW": "3",
        "PITCHOFF": """    R1 = DM(1, I1);                       // PITCH: 64 is none, one semitone a step (after the last pitch, so GLIDE ignores it)
    R2 = 0x4000;
    R1 = R1 - R2;
    F1 = FLOAT R1;
    F0 = F0 + F1;""",
        "LEVEL": "    R1 = @f(100/127);                     // the level is the track's LEV",
        "POOL": "1" if p0 is not None else "0",
        "STOCK": "1" if stock else "0",
        "POOLSLOT": "" if p0 is None else """    R5 = DM(DK_IN_W_TRACK, I2);           // the track's own entry of the stock-slot table, nothing else
    R1 = 15;
    R5 = MIN(R5, R1);
    R1 = 0;
    R5 = MAX(R5, R1);
    R6 = PASS R5;
    JUMP _fs_n_picked;""" if stock else f"""    R0 = DM(0, I1);                       // OSC {p0} .. {p0 + 15} is pool entry 0 .. 15
    R0 = LSHIFT R0 BY -8;
    R1 = {p0};
    R0 = R0 - R1;
    R1 = 0;
    R0 = MAX(R0, R1);
    R1 = 15;
    R5 = MIN(R0, R1);""",
        "XLTDATA": "\n".join(lines) + "\n",
    })
    d.update(insert_effect())
    if oneshot:
        d.update({
            "PCMLOOP": "    // one-shot: no loop option",
            "PCMDIR": """    R1 = DM(55, I3);                      // reverse: the cursor runs down
    R1 = PASS R1;
    IF NE R0 = -R0;""",
            "NOTEHOOK": """    R0 = DM(2, I1);                       // EDIT, for the sample's start and direction below (I1 moves to the pool)
    DM(56, I3) = R0;""",
            "PCMSTART": """    // EDIT 0 .. 63: forward from EDIT / 64 of the sample; 64 .. 127: reverse, from the end down, starting (EDIT - 64) / 64 in
    R2 = DM(56, I3);
    R6 = 0x4000;
    R8 = 0;
    COMP(R2, R6);
    IF LT JUMP _fs_n_fwd;
    R8 = 1;
    R2 = R2 - R6;
_fs_n_fwd:
    DM(55, I3) = R8;
    F2 = FLOAT R2;
    F6 = FLOAT R0;
    F2 = F2 * F6;
    R6 = @f(1/16384);
    F2 = F2 * F6;
    R2 = FIX F2;
    R6 = R0 - 1;
    R2 = MIN(R2, R6);
    R8 = PASS R8;
    IF NE R2 = R6 - R2;
    DM(46, I3) = R2;""",
        })
    return d


def generate(template, ident, subs, dst):
    w = int(subs.get("COMBW", "2048"))  # the comb line in words; the state layout follows it
    subs = dict(subs, COMBW=str(w), CLEAR=str((64 + w) * 4), PCMBUF=str((66 + w) * 4), SBYTES=str((66 + w) * 4 + 128 + 4 * int(subs.get("IFXWORDS", "0"))))
    ring = (66 + w) * 4 + 128  # the insert effect's line, after the PCM block
    text = template
    if subs.get("POOL", "1") == "0":  # no sample pool: the pool code and table go, so the module takes no pool client
        text = re.sub(r"//@pool\{\n.*?//@pool\}\n?", "", text, flags=re.S)
    else:
        text = re.sub(r"//@pool[{}]\n?", "", text)
    if subs.get("STOCK", "0") == "1":  # the track's stock-slot entry: core/dsp-voice's table, no table of the module's own
        text = re.sub(r"\.PKDATA _@ID@_sample_(rec|ctl), \d+;[^\n]*\n", "", text)
        text = text.replace("_@ID@_sample_rec", "_dv_strk_rec").replace("_@ID@_sample_ctl", "_dv_strk_ctl")
        text = text.replace(".EXTERN _dv_exp2;\n", ".EXTERN _dv_exp2;\n.EXTERN _dv_strk_rec;\n.EXTERN _dv_strk_ctl;\n", 1)
    names = set(subs)
    subs = {k: v for k, v in subs.items() if k not in ("STOCK", "IFXWORDS")}
    head = f"// Generated by the engine generator of the Freesynth module (gen/gen.py) for {ident}: do not edit, edit its gen/engine.s.in.\n"
    for k, v in subs.items():
        text = text.replace(f"@{k}@", v)
    text = text.replace("@IFXRING@", str(ring))
    text = text.replace("@ID@", ident)
    loops = "".join(loop(t) for t in TYPES)
    text = text.replace("@LOOPS@", loops.replace("JUMP _fs_store", "JUMP _fs_render_end") if "IFXWORDS" in names else loops)
    text = text.replace("@CHORDS@", chord_select())
    text = re.sub(r"@f\(((?:[^()]|\([^()]*\))*)\)", lambda m: fx(eval(m.group(1))), text)
    assert "@" not in text, re.findall(r"@\w+", text)
    with open(dst, "w") as f:
        f.write(head + text)


def main():
    template = open(os.path.join(HERE, "engine.s.in")).read()
    generate(template, "freesynth", FREESYNTH, os.path.join(MODULES, "freesynth", "src", "dsp", "freesynth.s"))
    for ident, oneshot in (("nusynth", False), ("nusample", True)):
        d = os.path.join(MODULES, ident, "src", "dsp")
        if os.path.isdir(d):
            generate(template, ident, nu(TABLES[ident], oneshot, ident in STOCK), os.path.join(d, ident + ".s"))


if __name__ == "__main__":
    main()
