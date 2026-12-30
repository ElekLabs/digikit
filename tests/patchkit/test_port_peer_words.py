"""`cf_peer_words` matches a masked signature in the peer CPU's program and places the anchor at its load address (synthetic image, no database)."""

import hashlib

import pytest

from tools.patchkit import port_resolve as pr

PEER_BASE = 0x4000_0400


class FakeCf(pr.CfFacts):
    def __init__(self, peer: bytes | None):
        self.name = "fake"
        self.main = b"\0" * 64
        self.base = 0x4010_0000
        self.peer = peer
        self.peer_base = PEER_BASE


def image() -> bytes:
    peer = bytearray(0x100)
    peer[0x20:0x30] = bytes(range(0xA0, 0xB0))
    return bytes(peer)


RULE = {
    "name": "t",
    "kind": "cf_peer_words",
    "as": "code",
    "words": [0xA0A1A2A3, "*", 0xA8A9AAAB],
    "offset": 6,
    "len": 4,
}


def test_the_anchor_is_the_load_address_plus_the_match_and_offset():
    a = pr.resolve_cf_anchor(FakeCf(image()), RULE)
    assert (a["kind"], a["addr"], a["len"]) == ("code", PEER_BASE + 0x26, 4)
    assert a["space"] == "peer"
    assert a["sha256"] == hashlib.sha256(bytes([0xA6, 0xA7, 0xA8, 0xA9])).hexdigest()


def test_a_signature_found_twice_is_an_error():
    peer = bytearray(image())
    peer[0x60:0x70] = peer[0x20:0x30]
    with pytest.raises(pr.ResolveError, match="2 rows"):
        pr.resolve_cf_anchor(FakeCf(bytes(peer)), RULE)


def test_a_device_without_a_peer_program_is_an_error():
    with pytest.raises(pr.ResolveError, match="no peer program"):
        pr.resolve_cf_anchor(FakeCf(None), RULE)
