"""Decisions of the Python port-file owner: a missing required file fails, a duplicate name fails, write_port deletes only what it generated."""

import pytest

from tools.patchkit.port_files import (
    HEADER,
    PortFileError,
    load_concern,
    port_text,
    write_port,
)

HEAD = '[port]\nversion = "1"\n'


def anchor(name: str) -> str:
    return f'[[anchor]]\nname = "{name}"\naddr = 1\n'


def make(tmp_path, **files):
    d = tmp_path / "ports" / "dev-1.0"
    d.mkdir(parents=True)
    (d / "port.toml").write_text(HEAD)
    for rel, text in files.items():
        (d / rel).write_text(text)
    return tmp_path


def test_a_missing_required_concern_names_the_port_and_file_and_optional_gives_empty(
    tmp_path,
):
    root = make(tmp_path, **{"usb.toml": anchor("cf.usb.value.a")})
    assert load_concern("dev-1.0", "usb", root)["anchor"]
    with pytest.raises(PortFileError, match=r"port dev-1.0: dsp/fx.toml is missing"):
        load_concern("dev-1.0", "dsp/fx", root)
    assert load_concern("dev-1.0", "dsp/fx", root, optional=True) == {}


def test_the_same_anchor_in_two_files_is_an_error(tmp_path):
    root = make(
        tmp_path,
        **{"usb.toml": anchor("cf.usb.value.a"), "main.toml": anchor("cf.usb.value.a")},
    )
    with pytest.raises(PortFileError, match="declared in main.toml and in usb.toml"):
        port_text("dev-1.0", root)


def test_write_port_removes_only_files_it_generated_and_refuses_a_non_port_folder(
    tmp_path,
):
    root = make(tmp_path)
    d = root / "ports" / "dev-1.0"
    (d / "old.toml").write_text(HEADER + "x = 1\n")
    (d / "hand.toml").write_text("x = 2\n")
    write_port(d, {"port.toml": HEADER + HEAD})
    assert not (d / "old.toml").exists() and (d / "hand.toml").exists()
    fw = root / "ports" / "fw"
    fw.mkdir()
    (fw / "decl.toml").write_text(HEADER)
    for bad in (fw, d / "port.toml"):
        with pytest.raises(PortFileError, match="not a port folder"):
            write_port(bad, {})
    assert (fw / "decl.toml").exists()
