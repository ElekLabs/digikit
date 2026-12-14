"""The training side of native_pgo: which trainings are current, the per-device builds and the clean-up of old output.

The key, the store and the resolution policy are tools/devtools/pgo/ (tests in tools/devtools/tests/pgo-*.test.mjs)."""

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


def test_run_env_gives_a_dt2_run_the_lists_of_the_dt2_core(monkeypatch, tmp_path):
    from tools.devtools import core_store
    from tools.emulator import coupled

    monkeypatch.setattr(core_store, "library_env", lambda *a, **k: {})
    monkeypatch.setattr(digi_env, "fast_env", lambda env, syx=None, **k: {})
    syx = tmp_path / "dt2.syx"
    syx.write_bytes(b"x")
    monkeypatch.setattr(digi_env, "device_for_syx", lambda path: "dt2")
    monkeypatch.delenv("SHARC_FAST_REGIONS_2", raising=False)
    env = coupled.run_env(
        {"SHARC_FAST_REGIONS": "", "SHARC_BLOCKTRANS": "0x2"}, syx=syx
    )
    assert env["SHARC_FAST_REGIONS_2"] == "" and env["SHARC_BLOCKTRANS_2"] == "0x2"
    assert "SHARC_FAST_REGIONS" not in env and "SHARC_BLOCKTRANS" not in env
    monkeypatch.setattr(digi_env, "device_for_syx", lambda path: "dn2")
    env = coupled.run_env({"SHARC_BLOCKTRANS": "0x2"}, syx=syx)
    assert env["SHARC_BLOCKTRANS"] == "0x2" and "SHARC_BLOCKTRANS_2" not in env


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


def test_not_current_notice_names_the_command_per_device():
    key = "ab" * 32
    assert "NOT current" in native_pgo.not_current_notice("dn2", key)
    assert native_pgo.not_current_notice("dn2", key).endswith(
        "native_pgo train --set-current"
    )
    assert native_pgo.not_current_notice("both", key).endswith(
        "native_pgo train --device both --set-current"
    )


@pytest.mark.parametrize(
    ("set_current", "at_main", "head", "origin", "expected"),
    [
        (True, False, "a", "b", True),
        (False, True, "a", "a", True),
        (False, True, "a", "b", False),
        (False, True, None, None, False),
        (False, False, "a", "a", False),
    ],
)
def test_decide_set_current(set_current, at_main, head, origin, expected):
    assert native_pgo.decide_set_current(set_current, at_main, head, origin) is expected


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


def test_a_training_with_a_current_profile_is_skipped(tmp_path, monkeypatch):
    profile, saved = record_training(tmp_path, monkeypatch)
    assert current("dn2", "k" * 64, False, True, desktop="d1")
    assert saved and saved[0][2] is True  # --set-current still applies
    saved.clear()
    assert current("dn2", "k" * 64, False, False, desktop="d1")
    assert not saved  # a skip writes nothing without --set-current
    # --force, another key, another desktop digest, another input, a missing profile file: train
    assert not current("dn2", "k" * 64, True, False, desktop="d1")
    assert not current("dn2", "z" * 64, False, False, desktop="d1")
    assert not current("dn2", "k" * 64, False, False, desktop="d2")
    assert not current("dn2", "k" * 64, False, False, {"regions": "r2"}, desktop="d1")
    profile.unlink()
    assert not current("dn2", "k" * 64, False, False, desktop="d1")


def test_a_manifest_without_recorded_inputs_is_not_current(tmp_path, monkeypatch):
    record_training(tmp_path, monkeypatch)
    manifest_path = next((tmp_path / "pgo-state" / "by-key").iterdir())
    manifest = json.loads(manifest_path.read_text())
    del manifest["inputs"]
    manifest_path.write_text(json.dumps(manifest))
    assert not current("dn2", "k" * 64, False, False, desktop="d1")


def test_fixture_content_that_changed_trains_again(tmp_path, monkeypatch):
    record_training(
        tmp_path,
        monkeypatch,
        fixtures={"dn2": {"sha256": "a", "directory": "/lane-a/fx"}},
    )
    key = "k" * 64
    # the same content in another lane's directory is current
    assert current(
        "both",
        key,
        False,
        False,
        fixtures={"dn2": {"sha256": "a", "directory": "/lane-b/fx"}},
    )
    assert not current("both", key, False, False, fixtures={"dn2": {"sha256": "b"}})


def test_training_inputs_follow_workload_ready_inputs_and_regions(
    tmp_path, monkeypatch
):
    from tools.emulator import dt2_sample_check

    files = {}
    for name in ("scen.json", "ready.bin", "card.img"):
        files[name] = tmp_path / name
        files[name].write_text(name)
    monkeypatch.setattr(native_pgo, "ROOT", tmp_path)
    monkeypatch.setattr(native_pgo, "DN2_WORKLOAD", [("scen.json", ["a"])])
    monkeypatch.setattr(native_pgo, "DT2_WORKLOAD", [("scen.json", ["b"])])
    monkeypatch.setattr(native_pgo, "REPLAYS", {"dn2": ("scen.json", "c", None)})
    monkeypatch.setattr(
        digi_env, "ready_inputs", lambda *a, **k: {"firmware": files["ready.bin"]}
    )
    monkeypatch.setattr(
        dt2_sample_check,
        "card_inputs",
        lambda: (
            {"firmware": files["ready.bin"]},
            ["--card-image", str(files["card.img"])],
        ),
    )

    def inputs(regions="r1", runs=1):
        hasher = native_pgo.FileHasher(tmp_path / "hash-cache.json")
        return native_pgo.training_inputs(native_pgo.BOTH, hasher, regions, runs)

    record_training(tmp_path, monkeypatch, inputs=inputs())
    key = "k" * 64
    assert current("both", key, False, False, inputs())
    files["scen.json"].write_text("a workload edit")
    assert not current("both", key, False, False, inputs())
    files["scen.json"].write_text("scen.json")
    assert current("both", key, False, False, inputs())
    files["ready.bin"].write_text("another ready state")
    assert not current("both", key, False, False, inputs())
    files["ready.bin"].write_text("ready.bin")
    files["card.img"].write_text("another card")
    assert not current("both", key, False, False, inputs())
    files["card.img"].write_text("card.img")
    assert not current("both", key, False, False, inputs("another region list"))
    assert not current(
        "both", key, False, False, inputs(runs=3)
    )  # --runs 1 does not satisfy --runs 3
    monkeypatch.setattr(native_pgo, "REPLAYS", {"dn2": ("scen.json", "c", 9.0)})
    assert not current("both", key, False, False, inputs())  # a replay setting changed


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


def test_an_instrumented_library_is_restored_by_key_and_built_when_missing(
    tmp_path, monkeypatch
):
    from tools.devtools import core_store

    gen = tmp_path / "gen"
    gen.mkdir()
    (gen / "blocks_00.rs").write_text("fn a() {}")
    (gen / "image.rs").write_text('pub const IMAGE: &str = "dn2-1.12";\n')
    builds = []

    def build(plan, inputs, log=None):
        builds.append(log)
        lib = tmp_path / "built" / core_store.lib_name()
        lib.parent.mkdir(exist_ok=True)
        lib.write_bytes(b"library")
        return lib

    monkeypatch.setenv("DIGI_SHARC_PGO_INSTRUMENT_STORE", str(tmp_path / "store"))
    monkeypatch.setattr(digi_env, "check_generated", lambda gen: None)
    monkeypatch.setattr(digi_env, "rustc_version", lambda: "rustc 1")
    monkeypatch.setattr(core_store, "build_core", build)
    log = tmp_path / "lib.log"
    first = native_pgo.instrumented_library("dn2", gen, log)
    assert first.read_bytes() == b"library" and builds == [log]
    # the same key: restored, no second build
    assert native_pgo.instrumented_library("dn2", gen, log) == first
    assert len(builds) == 1
    # another gen file content: another key, built again
    (gen / "blocks_00.rs").write_text("fn b() {}")
    assert native_pgo.instrumented_library("dn2", gen, log) != first
    assert len(builds) == 2


def test_publish_profile_lands_content_addressed_in_the_store():
    merged = native_pgo.profile_store_root().parent / "merged.profdata"
    merged.write_bytes(b"profile")
    final = native_pgo.publish_profile(merged, "dt2")
    assert final.parent == native_pgo.store_dir("dt2") / "profiles"
    assert final.read_bytes() == b"profile"
    assert not merged.exists()
    assert not [p for p in final.parent.iterdir() if p.suffix == ".tmp"]


def test_evict_store_keeps_newest_keys_and_the_key_being_written():
    base = native_pgo.store_dir("dt2")
    (base / "profiles").mkdir(parents=True)
    keys = [f"k{n}" for n in range(8)]
    for n, key in enumerate(keys):
        profile = base / "profiles" / f"{key}.profdata"
        profile.write_bytes(b"x")
        record = base / "by-key" / f"{key}.json"
        record.parent.mkdir(exist_ok=True)
        record.write_text(json.dumps({"profdata": {"path": str(profile)}}))
        os.utime(record, (1000 + n, 1000 + n))
        os.utime(profile, (1000 + n, 1000 + n))
    removed = native_pgo.evict_store("dt2", "k0", now=10**9)
    assert sorted(removed) == ["k1", "k2", "k3"]
    left = {p.stem for p in (base / "by-key").iterdir()}
    assert left == {"k0", "k4", "k5", "k6", "k7"}
    assert {p.stem for p in (base / "profiles").iterdir()} == left


# --- the newest profile, the lock and the core errors ------------------------------
