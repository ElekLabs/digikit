"""What the launchers ask of native_pgo: the per-device PGO builds and the clean-up of old output.

The key, the store, the resolution policy and the training are tools/devtools/pgo/ (tests in tools/devtools/tests/pgo-*.test.mjs)."""

import json
import os
import pathlib

import pytest

from tools.emulator import (
    digi_env,
    native_pgo,
)


@pytest.fixture(autouse=True)
def private_store(tmp_path_factory, monkeypatch):
    """No test reads or writes the clone's real profile store."""
    monkeypatch.setenv(
        "DIGI_PGO_PROFILE_STORE", str(tmp_path_factory.mktemp("pgo-store"))
    )


# --- both: the two-core build -------------------------------------------------------


def test_each_device_profile_builds_into_its_own_pgo_use_dir(tmp_path, monkeypatch):
    from tools.emulator import native_target

    gen = tmp_path / "dn2"
    gen.mkdir()
    (gen / "image.rs").write_text("")
    monkeypatch.setattr(native_target, "TARGET_ROOT", tmp_path / "target")
    monkeypatch.setattr(native_pgo, "toolchain_rustc", lambda: "/fake/rustc")
    monkeypatch.setattr(native_pgo, "profile_use_flags", lambda profdata: profdata)
    env = {"SHARC_GEN_DIR": str(gen)}
    dirs = {
        device: native_pgo.plan_for("p", env, device).cargo_args[3]
        for device in ("dn2", "dt2", "both")
    }
    assert len(set(dirs.values())) == 3
    assert dirs["dn2"].endswith("/pgo-use")  # the launcher's reserved dir
    assert dirs["both"].endswith("/pgo-use-both")
    for device, target in dirs.items():
        assert str(native_pgo.pgo_binary(env, device)).startswith(target)


def test_each_device_sets_the_region_lists_of_its_own_engine_slot():
    env = {
        "SHARC_FAST_REGIONS": "0x1",
        "SHARC_BLOCKTRANS": "0x2",
        "NOTE_EVENTS": "trig",
    }
    assert digi_env.slot_env("dn2", env) == env
    assert digi_env.slot_env("dt2", env) == {
        "SHARC_FAST_REGIONS_2": "0x1",
        "SHARC_BLOCKTRANS_2": "0x2",
        "NOTE_EVENTS": "trig",
    }


# --- clean -------------------------------------------------------------------------------

NOW = 1_800_000_000.0
DAY = 86400


@pytest.fixture
def pgo(tmp_path):
    root = tmp_path / "pgo"
    state = root / "dn2" / "tri"
    (state / "profiles").mkdir(parents=True)
    (state / "by-key").mkdir()
    return root, state


def age(path, days):
    when = NOW - days * DAY
    os.utime(path, (when, when), follow_symlinks=False)


def manifest(state, name, where=None):
    where = where or state / "profiles"
    (state / "manifest.json").write_text(
        json.dumps({"profdata": {"path": str(where / f"{name}.profdata")}})
    )


def clean(pgo, days=14):
    root, state = pgo
    plan = native_pgo.plan_clean(state, days, now=NOW, root=root)
    native_pgo.apply_clean(plan, root=root)
    return plan


def test_clean_never_follows_a_symlink(pgo, tmp_path):
    root, state = pgo
    manifest(state, "m")
    outside = tmp_path / "outside"
    outside.mkdir()
    (outside / "keep").write_text("x")
    age(outside / "keep", 90)
    (state / "bench-link").symlink_to(outside)
    age(state / "bench-link", 90)
    (state / "bench-real").mkdir()
    (state / "bench-real" / "inner").symlink_to(outside)
    age(state / "bench-real", 90)
    age(state / "bench-real" / "inner", 90)
    clean(pgo)
    assert (outside / "keep").exists()
    assert not (state / "bench-link").is_symlink()
    assert not (state / "bench-real").exists()


def test_clean_refuses_a_state_dir_outside_the_pgo_root(pgo, tmp_path):
    root, state = pgo
    other = tmp_path / "other"
    (other / "profiles").mkdir(parents=True)
    old = other / "bench-1"
    old.mkdir()
    age(old, 90)
    plan = native_pgo.plan_clean(other, 14, now=NOW, root=root)
    assert plan.items == [] and old.exists()


def record_training(tmp_path, monkeypatch, desktop="d1", fixtures=None, inputs=None):
    """A by-key manifest with its profile file, in a temp state dir."""
    state = tmp_path / "pgo-state"
    profile = state / "profiles" / "p.profdata"
    profile.parent.mkdir(parents=True)
    profile.write_bytes(b"profile")
    manifest = {
        "key": "k" * 64,
        "desktop_sha256": desktop,
        "inputs": {"regions": "r1"} if inputs is None else inputs,
        "profdata": {"path": str(profile)},
        **({"fixtures": fixtures} if fixtures is not None else {}),
    }
    (state / "by-key").mkdir()
    (state / "by-key" / f"{'k' * 64}.json").write_text(json.dumps(manifest))

    def record(device, key=None):
        path = state / "by-key" / f"{key}.json"
        if not path.is_file():
            return {"record": None, "profile": None}
        found = json.loads(path.read_text())
        return {"record": found, "profile": found["profdata"]["path"]}

    monkeypatch.setattr(native_pgo.wb_pgo, "record", record)
    saved = []
    monkeypatch.setattr(native_pgo, "save_manifest", lambda *args: saved.append(args))
    return profile, saved


INPUTS = {"regions": "r1"}


def current(device, key, force, set_current, inputs=INPUTS, **kwargs):
    return native_pgo.current_training(
        device, key, force, set_current, inputs, **kwargs
    )


def test_a_profile_covers_the_libraries_of_its_training_target():
    assert native_pgo.profile_devices("dn2") == ("dn2",)
    assert native_pgo.profile_devices("dt2") == ("dt2",)
    assert native_pgo.profile_devices("both") == ("dn2", "dt2")
    plan = native_pgo.LaunchPlan([], [], {}, profdata="/p.profdata", device="both")
    assert native_pgo.library_profiles(plan) == {
        "dn2": pathlib.Path("/p.profdata"),
        "dt2": pathlib.Path("/p.profdata"),
    }
    # no plan, or no profile: the plain libraries
    assert native_pgo.library_profiles(None) == {}
    assert native_pgo.library_profiles(native_pgo.LaunchPlan([], [], {})) == {}


def test_fresh_profiles_prefer_the_both_profile_and_fall_back_to_the_device(
    monkeypatch,
):
    def launch_plan(environ, target, required=True):
        profiles = {"dn2": "/dn2.p", "both": None, "dt2": "/dt2.p"}
        path = profiles[target]
        return (native_pgo.LaunchPlan([], [], {}, path, target) if path else None), ""

    monkeypatch.setattr(native_pgo, "launch_plan", launch_plan)
    assert native_pgo.fresh_profiles(["dn2", "dt2"], {}) == {
        "dn2": pathlib.Path("/dn2.p"),
        "dt2": pathlib.Path("/dt2.p"),
    }
    monkeypatch.setattr(
        native_pgo,
        "launch_plan",
        lambda environ, target, required=True: (
            native_pgo.LaunchPlan([], [], {}, "/both.p", target)
            if target == "both"
            else None,
            "",
        ),
    )
    assert native_pgo.fresh_profiles(["dn2"], {}) == {"dn2": pathlib.Path("/both.p")}


# --- the newest profile, the lock and the core errors ------------------------------
