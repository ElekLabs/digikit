"""The SAT and RND multiplier rows, all eight forms in every format, against
values worked out from the manual's definition (PGR Table 12-5 for the
opcodes, Table 3-5 for the saturation bounds, p.3-11 for the round at bit 32)
rather than from the oracle's own tables.

Opcode bits (Table 12-5): SAT is 0000 F d b x and RND is 0001 1 d b x, where
d=1 writes the accumulator named by b (0 = MRF, 1 = MRB) and d=0 writes RN,
b picks the source, and x is the signed bit; F is the fractional bit of SAT.
"""

import unittest
from importlib import import_module

T = import_module("tools.sharc_dev.sharc_trace")
from support.sharc_trace_build import full_compute  # noqa: E402

# (destination, source) -> the two bits d, b, spelled as in Table 12-5.
FORMS = {
    ("RN", "MRF"): 0b000,
    ("RN", "MRB"): 0b010,
    ("MRF", "MRF"): 0b100,
    ("MRB", "MRB"): 0b110,
}

# Distinct accumulators, so a read of the wrong source shows.
MRF_VALUES = [0, 5, -5, 2**31 - 1, 2**31, 2**32 + 7, -(2**31), -(2**31) - 1]
MRF_VALUES += [2**63 - 1, 2**63, 2**64 + 3, -(2**63), -(2**63) - 1, 2**70, -(2**70)]
MRF_VALUES += [0x7FFF_FFFF_8000_0000, -0x7FFF_FFFF_8000_0000, 2**64 - 1, 2**64]

SENTINEL_RN = T.Const(0xDEADBEEF)


def sat_expected(acc: int, fractional: bool, signed: bool) -> int:
    """Table 3-5: the accumulator limited to the format's range."""
    if fractional:
        hi, lo = (2**63 - 1, -(2**63)) if signed else (2**64 - 1, 0)
    else:
        hi, lo = (2**31 - 1, -(2**31)) if signed else (2**32 - 1, 0)
    return max(lo, min(hi, acc))


def rnd_expected(acc: int) -> int:
    """p.3-11: round to nearest at bit 32 of the 80-bit value, half up."""
    return ((acc + 2**31) & ~0xFFFFFFFF) & (2**80 - 1)


def signed80(raw: int) -> int:
    raw &= 2**80 - 1
    return raw - 2**80 if raw >> 79 else raw


def run(opcode: int, mrf: int, mrb: int):
    special = {"MRF": T._mr_from_signed(mrf), "MRB": T._mr_from_signed(mrb)}
    return T._compute(full_compute(1, opcode, 3, 0, 0), False, {}, special)


class SatRndDecodeTest(unittest.TestCase):
    def check_dest(self, dest, rn, value, expected_raw, word_hi):
        """The named destination got the value and nothing else was written."""
        if dest == "RN":
            self.assertEqual(rn, 3)
            word = (expected_raw >> (32 if word_hi else 0)) & 0xFFFFFFFF
            self.assertEqual(value, T.Const(word))
        else:
            self.assertEqual(rn, dest)
            self.assertEqual(value.signed(), signed80(expected_raw))

    def test_sat_every_form_and_format(self):
        for (dest, src), form in FORMS.items():
            for fractional in (False, True):
                for signed in (False, True):
                    opcode = (int(fractional) << 3) | form | int(signed)
                    for acc in MRF_VALUES:
                        # The wanted accumulator holds ACC, the other its
                        # negation: a wrong source decodes to a wrong value.
                        other = -acc - 1
                        mrf, mrb = (acc, other) if src == "MRF" else (other, acc)
                        rn, value, _op, _flags = run(opcode, mrf, mrb)
                        want = sat_expected(acc, fractional, signed)
                        self.check_dest(dest, rn, value, want, fractional)

    def test_rnd_every_form_and_sign(self):
        for (dest, src), form in FORMS.items():
            for signed in (False, True):
                opcode = 0b00011000 | form | int(signed)
                for acc in MRF_VALUES:
                    other = -acc - 1
                    mrf, mrb = (acc, other) if src == "MRF" else (other, acc)
                    rn, value, _op, _flags = run(opcode, mrf, mrb)
                    self.check_dest(dest, rn, value, rnd_expected(acc), True)

    def test_other_accumulator_is_read_not_written(self):
        # A form never changes the accumulator it does not name: the result
        # tuple carries one destination, and it is the one the opcode names.
        for (dest, _src), form in FORMS.items():
            rn, _value, _op, _flags = run(0b00001000 | form | 1, 1 << 40, 2 << 40)
            self.assertEqual(rn, 3 if dest == "RN" else dest)

    def test_sat_and_rnd_rows_decode_every_slot(self):
        # Every opcode 0x00-0x0F and 0x18-0x1F decodes (no hole in the walk).
        for opcode in [*range(0x10), *range(0x18, 0x20)]:
            rn, _value, _op, _flags = run(opcode, 1 << 40, 3 << 40)
            self.assertTrue(rn == 3 or rn in ("MRF", "MRB"), hex(opcode))


if __name__ == "__main__":
    unittest.main()
