"""A patched image resolves to its stock base through its DKPR record (tools/emulator/digi_env.py)."""

from tools.emulator import digi_env
from tools.firmware import config

DT2_117 = config.stock("Digitakt_II_OS1.17.syx")


def test_unknown_file_has_no_patch_base_and_no_device(tmp_path):
    junk = tmp_path / "junk.syx"
    junk.write_bytes(b"\xf0" + b"x" * 200_000)  # looks like a .syx, has no record
    assert digi_env.patch_base(junk) is None
    assert digi_env.device_for_syx(junk) is None
    assert digi_env.base_firmware(junk) == junk


def test_device_and_base_come_from_the_record(monkeypatch, tmp_path):
    patched = tmp_path / "patched.syx"
    patched.write_bytes(b"patched bytes")
    monkeypatch.setattr(digi_env, "patch_base", lambda p: ("dt2", "cd" * 32))
    monkeypatch.setattr(digi_env, "stock_for_sha", lambda d: DT2_117)
    assert digi_env.device_for_syx(patched) == "dt2"
    assert digi_env.base_firmware(patched) == DT2_117
