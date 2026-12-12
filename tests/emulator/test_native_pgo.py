"""The PGO profile key covers the emulation crates, not the desktop UI crate."""

import json
import os
import pathlib
import subprocess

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


PACKAGES = ["packages/emulator/sharc", "packages/emulator/machine"]
GRAPH = native_pgo.Graph(PACKAGES, "locked-0")


@pytest.fixture
def tree(tmp_path, monkeypatch):
    """A tiny repo with a trained profile manifest for it."""
    for rel, text in {
        "packages/emulator/sharc/lib.rs": "a",
        "packages/emulator/machine/lib.rs": "b",
        "apps/desktop/src-tauri/main.rs": "ui",
        "Cargo.toml": "[workspace]",
        "Cargo.lock": "lock",
        "gen/core.rs": "core",
    }.items():
        path = tmp_path / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    state = tmp_path / "state"
    state.mkdir()
    toolchain = tmp_path / "toolchain"
    toolchain.mkdir()
    monkeypatch.setattr(native_pgo, "ROOT", tmp_path)
    monkeypatch.setattr(
        native_pgo, "state_dir", lambda triple=None, device="dn2": state
    )
    monkeypatch.setattr(native_pgo, "store_dir", lambda device="dn2": state)
    monkeypatch.setattr(native_pgo, "toolchain_dir", lambda: toolchain)
    monkeypatch.setattr(native_pgo, "rustc_version", lambda: "rustc 1.98.1")
    monkeypatch.setattr(native_pgo, "supported_host", lambda: True)
    monkeypatch.setattr(native_pgo, "tree_graph", lambda device: GRAPH)
    profdata = state / "p.profdata"
    profdata.write_bytes(b"profile")
    hasher = native_pgo.FileHasher(state / "hash-cache.json")
    components, _ = native_pgo.compute_components(GRAPH, tmp_path / "gen", hasher)
    manifest = {
        "components": components,
        "packages": PACKAGES,
        "desktop_sha256": native_pgo.desktop_digest(hasher),
        "profdata": {"path": str(profdata)},
    }
    (state / "manifest.json").write_text(json.dumps(manifest))
    return tmp_path


def state(tree):
    return native_pgo.check_state(tree / "gen", "")


def test_sources_plus_generated_change_is_stale(tree):
    (tree / "packages/emulator/sharc/lib.rs").write_text("a changed")
    (tree / "gen/core.rs").write_text("new core")
    status, detail, _ = state(tree)
    assert status == "stale"
    assert "sources" in detail and "generated" in detail


def trained_here(tree, name="lane.profdata"):
    """Write by-key/<key>.json for the tree as it is now, with its own profile file."""
    state_dir = tree / "state"
    hasher = native_pgo.FileHasher(state_dir / "hash-cache.json")
    components, _ = native_pgo.compute_components(GRAPH, tree / "gen", hasher)
    profdata = state_dir / name
    profdata.write_bytes(b"lane profile")
    manifest = {
        "key": native_pgo.key_of(components),
        "components": components,
        "packages": PACKAGES,
        "desktop_sha256": native_pgo.desktop_digest(hasher),
        "profdata": {"path": str(profdata)},
    }
    native_pgo.write_json_atomic(
        native_pgo.by_key_dir() / f"{manifest['key']}.json", manifest
    )
    return profdata


def test_exact_key_match_uses_its_profile_while_the_shared_manifest_is_stale(tree):
    (tree / "packages/emulator/sharc/lib.rs").write_text("a lane edit")
    assert state(tree)[0] == "stale"
    lane = trained_here(tree)
    assert state(tree) == ("ok", str(lane), False)
    assert native_pgo.current_profile(gen=tree / "gen") == str(lane)


def test_key_miss_falls_back_to_the_shared_manifest(tree):
    trained_here(tree)  # the key of the tree as trained
    (tree / "packages/emulator/sharc/lib.rs").write_text("another edit")
    status, detail, _ = state(tree)
    assert (status, detail) == ("stale", "changed: sources")
    assert native_pgo.current_profile(gen=tree / "gen") == str(
        tree / "state" / "p.profdata"
    )


def test_exact_match_without_its_profile_file_is_not_used(tree):
    (tree / "packages/emulator/sharc/lib.rs").write_text("a lane edit")
    trained_here(tree).unlink()
    assert state(tree)[0] == "stale"


# --- both: the two-core build -------------------------------------------------------


@pytest.fixture
def both(tree, monkeypatch):
    """The tree with a second generated core and a manifest trained for device `both`."""
    # The real shared out/ may hold a reset fixture; it must not change this workload.
    monkeypatch.setattr(native_pgo, "RESET_FIXTURE_DIR", tree / "no-reset-fixture")
    (tree / "gen2").mkdir()
    (tree / "gen2/core.rs").write_text("dt2 core")
    state_both = tree / "state-both"
    state_both.mkdir()
    monkeypatch.setattr(
        native_pgo,
        "state_dir",
        lambda triple=None, device="dn2": (
            state_both if device == "both" else tree / "state"
        ),
    )
    monkeypatch.setattr(
        native_pgo,
        "store_dir",
        lambda device="dn2": state_both if device == "both" else tree / "state",
    )
    hasher = native_pgo.FileHasher(state_both / "hash-cache.json")
    components, _ = native_pgo.compute_components(
        GRAPH, tree / "gen", hasher, gen2=tree / "gen2"
    )
    (state_both / "manifest.json").write_text(
        json.dumps(
            {
                "components": components,
                "packages": PACKAGES,
                "desktop_sha256": native_pgo.desktop_digest(hasher),
                "profdata": {"path": str(tree / "state" / "p.profdata")},
            }
        )
    )
    return tree


def both_state(tree):
    return native_pgo.check_state(tree / "gen", "", "", "both", tree / "gen2")


def test_both_key_covers_the_second_core_and_the_workload(tree):
    hasher = native_pgo.FileHasher(tree / "state" / "hash-cache.json")
    (tree / "gen2").mkdir()
    (tree / "gen2/core.rs").write_text("dt2 core")
    one, _ = native_pgo.compute_components(GRAPH, tree / "gen", hasher)
    two, _ = native_pgo.compute_components(
        GRAPH, tree / "gen", hasher, gen2=tree / "gen2"
    )
    assert "generated2" not in one
    assert two["generated2"] != two["generated"]
    assert two["features"] == one["features"]
    assert two["workload"] == "both-v1"
    assert two["devices"] == "generated=dn2,generated2=dt2"
    assert native_pgo.key_of(one) != native_pgo.key_of(two)


@pytest.mark.integration
def test_both_profile_is_current_until_either_core_changes(both):
    assert both_state(both)[:2] == ("ok", str(both / "state" / "p.profdata"))
    (both / "gen2/core.rs").write_text("new dt2 core")
    assert both_state(both)[:2] == ("stale", "changed: generated2")
    (both / "gen2/core.rs").write_text("dt2 core")
    (both / "gen/core.rs").write_text("new dn2 core")
    assert both_state(both)[:2] == ("stale", "changed: generated")


def test_each_device_profile_builds_into_its_own_pgo_use_dir(tmp_path, monkeypatch):
    from tools.emulator import native_target

    gen = tmp_path / "dn2"
    gen.mkdir()
    (gen / "image.rs").write_text("")
    monkeypatch.setattr(native_target, "TARGET_ROOT", tmp_path / "target")
    monkeypatch.setattr(native_pgo, "toolchain_rustc", lambda: "/fake/rustc")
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
    monkeypatch.setattr(native_pgo, "store_dir", lambda device="dn2": state)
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


def test_link_current_creates_replaces_and_removes_the_link(tmp_path, monkeypatch):
    state = tmp_path / "state"
    (state / "profiles").mkdir(parents=True)
    first = state / "profiles" / "a.profdata"
    second = state / "profiles" / "b.profdata"
    first.write_bytes(b"a")
    second.write_bytes(b"b")
    found = {"profile": str(first)}
    monkeypatch.setattr(native_pgo, "store_dir", lambda device="dn2": state)
    monkeypatch.setattr(
        native_pgo, "newest_profile", lambda d, e=None: found["profile"]
    )
    link = state / "current.profdata"

    assert native_pgo.link_current("both") == link
    assert os.readlink(link) == "profiles/a.profdata"

    found["profile"] = str(second)
    native_pgo.link_current("both")
    assert os.readlink(link) == "profiles/b.profdata"
    assert link.read_bytes() == b"b"

    found["profile"] = None
    assert native_pgo.link_current("both") is None
    assert not link.is_symlink()


def metadata(packages, edges, root="app"):
    """A `cargo metadata` document: PACKAGES are (name, version, local) and EDGES (from, to, kind)."""
    return json.dumps(
        {
            "packages": [
                {
                    "id": name,
                    "name": name,
                    "version": version,
                    "source": None if local else "registry+crates-io",
                    "manifest_path": f"{native_pgo.ROOT}/packages/{name}/Cargo.toml",
                }
                for name, version, local in packages
            ],
            "resolve": {
                "root": root,
                "nodes": [
                    {
                        "id": name,
                        "features": [],
                        "deps": [
                            {"pkg": to, "dep_kinds": [{"kind": kind}]}
                            for frm, to, kind in edges
                            if frm == name
                        ],
                    }
                    for name, _, _ in packages
                ],
            },
        }
    )


def graph_of(monkeypatch, document):
    class Done:
        stdout = document
        returncode = 0

    monkeypatch.setattr(native_pgo.subprocess, "run", lambda *a, **k: Done)
    return native_pgo.binary_graph("dt2")


def test_the_graph_holds_what_the_binary_links_and_nothing_else(monkeypatch):
    packages = [
        ("app", "0.1.0", True),
        ("hot", "0.1.0", True),
        ("lib", "1.0.0", False),
        ("unrelated", "0.1.0", True),
        ("other-lib", "1.0.0", False),
        ("testonly", "1.0.0", False),
    ]
    edges = [("app", "hot", None), ("hot", "lib", None), ("app", "testonly", "dev")]
    base = graph_of(monkeypatch, metadata(packages, edges))
    assert not any(d.endswith(("unrelated", "testonly")) for d in base.packages), (
        base.packages
    )
    assert any(d.endswith("/hot") for d in base.packages)
    # a version bump of a crate outside the binary leaves the lock digest as it was ...
    bumped = [
        (n, "9.9.9" if n in ("other-lib", "testonly") else v, loc)
        for n, v, loc in packages
    ]
    assert graph_of(monkeypatch, metadata(bumped, edges)).locked == base.locked
    # ... and of one in it moves it
    bumped = [(n, "2.0.0" if n == "lib" else v, loc) for n, v, loc in packages]
    assert graph_of(monkeypatch, metadata(bumped, edges)).locked != base.locked


def test_an_edit_outside_the_binary_graph_keeps_the_key(tree):
    hasher = native_pgo.FileHasher(tree / "state" / "hash-cache.json")
    before, _ = native_pgo.compute_components(GRAPH, tree / "gen", hasher)
    outside = tree / "services/machines/lib.rs"
    outside.parent.mkdir(parents=True)
    outside.write_text("x")
    after, _ = native_pgo.compute_components(GRAPH, tree / "gen", hasher)
    assert native_pgo.key_of(before) == native_pgo.key_of(after)
    moved = native_pgo.Graph(PACKAGES, "locked-1")
    assert native_pgo.key_of(before) != native_pgo.key_of(
        native_pgo.compute_components(moved, tree / "gen", hasher)[0]
    )


def launch(tree, monkeypatch, environ=None, device="dn2"):
    monkeypatch.setattr(native_pgo, "toolchain_rustc", lambda: "/fake/rustc")
    env = {"SHARC_GEN_DIR": str(tree / "gen"), **(environ or {})}
    return native_pgo.launch_plan(env, device)


def test_a_stale_profile_is_used_with_one_warning_naming_the_change(tree, monkeypatch):
    (tree / "packages/emulator/sharc/lib.rs").write_text("edited")
    plan, notice = launch(tree, monkeypatch)
    assert plan is not None and plan.profdata == str(tree / "state" / "p.profdata")
    assert "stale (changed: sources)" in notice
    assert "mise run perf:pgo" in notice


def test_a_current_profile_is_used_silently_apart_from_its_name(tree, monkeypatch):
    plan, notice = launch(tree, monkeypatch)
    assert plan is not None and "stale" not in notice


def test_no_profile_at_all_is_an_error_with_the_retrain_command(tree, monkeypatch):
    (tree / "state" / "manifest.json").unlink()
    with pytest.raises(SystemExit, match="mise run perf:pgo"):
        launch(tree, monkeypatch)
    with pytest.raises(SystemExit, match="no profile"):
        native_pgo.profile_for_tests("dn2", tree / "gen", {})


def test_builds_without_a_profile_by_design_are_plain_and_silent(tree, monkeypatch):
    (tree / "state" / "manifest.json").unlink()
    assert launch(tree, monkeypatch, {"DIGI_EMU_PGO": "0"}) == (None, "")
    assert launch(tree, monkeypatch, device="st") == (None, "")
    monkeypatch.setattr(native_pgo, "supported_host", lambda: False)
    assert launch(tree, monkeypatch) == (None, "")
    assert native_pgo.profile_for_tests("dn2", tree / "gen", {}) == (None, "off", "")


def test_a_test_build_gets_the_stale_profile_and_its_warning(tree):
    (tree / "packages/emulator/sharc/lib.rs").write_text("edited")
    profile, state, message = native_pgo.profile_for_tests("dn2", tree / "gen", {})
    assert profile == str(tree / "state" / "p.profdata")
    assert state == "stale" and "changed: sources" in message


def test_desktop_digest_ignores_build_output_but_not_rust_source(tree):
    crate = tree / native_pgo.DESKTOP_DIR
    hasher = native_pgo.FileHasher(tree / "state" / "hash-cache.json")
    before = native_pgo.desktop_digest(hasher)
    for rel in ("gen/schemas/x.json", "icons/a.png", "project.json"):
        (crate / rel).parent.mkdir(parents=True, exist_ok=True)
        (crate / rel).write_text("rebuilt")
    assert native_pgo.desktop_digest(hasher) == before
    (crate / "main.rs").write_text("changed code")
    assert native_pgo.desktop_digest(hasher) != before


def test_a_dt2_profile_is_resolved_against_the_dt2_core_not_the_launchers(
    monkeypatch,
):
    monkeypatch.setattr(native_pgo, "supported_host", lambda: True)
    seen = {}

    def check(gen, fast, blocktrans, device, gen2):
        seen[device] = gen
        return "ok", "/p.profdata"

    monkeypatch.setattr(native_pgo, "check", check)
    monkeypatch.setattr(
        native_pgo, "second_generated", lambda environ=None: pathlib.Path("/dt2-core")
    )
    environ = {"SHARC_GEN_DIR": "/dn2-core"}
    native_pgo.pgo_state(environ, "dt2")
    native_pgo.pgo_state(environ, "dn2")
    assert seen == {"dt2": pathlib.Path("/dt2-core"), "dn2": pathlib.Path("/dn2-core")}


def test_the_dt2_core_override_wins_over_the_launcher_core():
    environ = {"SHARC_GEN_DIR": "/dn2-core", "SHARC_GEN_DIR_DT2": "/own"}
    assert native_pgo.device_generated("dt2", environ) == pathlib.Path("/own")
    assert native_pgo.device_generated("dn2", environ) == pathlib.Path("/dn2-core")


def test_an_instrumented_library_is_restored_by_key_and_built_when_missing(
    tmp_path, monkeypatch
):
    from tools.devtools import core_store, emud_key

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
    monkeypatch.setattr(emud_key, "rustc_version", lambda: "rustc 1")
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


def test_training_and_lookup_compute_the_same_dt2_key(monkeypatch, tmp_path):
    """SHARC_GEN_DIR names the launcher's DN2 core: the dt2 training (`dt2_generated`) and every lookup ignore it."""
    dt2_core = tmp_path / "dt2-core"
    monkeypatch.setattr(native_pgo, "second_generated", lambda environ=None: dt2_core)
    monkeypatch.setenv("SHARC_GEN_DIR", str(tmp_path / "dn2-core"))
    monkeypatch.delenv("SHARC_GEN_DIR_DT2", raising=False)
    seen = []

    def resolve(device, gen=None, gen2=None, *rest):
        seen.append(gen)
        return native_pgo.Resolved(None, "missing", "x")

    monkeypatch.setattr(native_pgo, "resolve", resolve)
    monkeypatch.setattr(native_pgo, "supported_host", lambda: True)
    assert native_pgo.dt2_generated() == dt2_core  # what cmd_train_dt2 keys with
    native_pgo.pgo_state({"SHARC_GEN_DIR": str(tmp_path / "dn2-core")}, "dt2")
    native_pgo.current_profile("dt2", native_pgo.device_generated("dt2"))
    assert seen == [dt2_core, dt2_core]


class _VanishingHasher:
    """Hashes by name; `vanish` files raise FileNotFoundError for the first `times` calls each pass."""

    def __init__(self, vanish, times):
        self.vanish, self.times, self.calls = vanish, times, 0

    def digest(self, path):
        if path.name == self.vanish and self.calls < self.times:
            self.calls += 1
            raise FileNotFoundError(2, "gone", str(path))
        return path.name


def test_tree_digest_retries_after_a_file_vanishes(tmp_path):
    (tmp_path / "a.rs").write_text("a")
    (tmp_path / "b.rs").write_text("b")
    steady = native_pgo.tree_digest(_VanishingHasher("", 0), tmp_path, tmp_path, set())
    got = native_pgo.tree_digest(_VanishingHasher("b.rs", 1), tmp_path, tmp_path, set())
    assert got == steady == (got[0], 2)


def test_tree_digest_raises_when_the_tree_keeps_changing(tmp_path):
    (tmp_path / "a.rs").write_text("a")
    hasher = _VanishingHasher("a.rs", 99)
    with pytest.raises(RuntimeError, match="changing under a concurrent writer"):
        native_pgo.tree_digest(hasher, tmp_path, tmp_path, set())
    assert hasher.calls == native_pgo.DIGEST_ATTEMPTS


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


def test_without_a_manifest_the_newest_stored_profile_is_used_and_none_is_missing():
    """A key no record matches falls back to the newest profile of the device (stale, as before the store)."""
    assert native_pgo.read_manifest("dt2") is None
    base = native_pgo.store_dir("dt2")
    (base / "by-key").mkdir(parents=True)
    (base / "profiles").mkdir()
    for key, mtime in [("old", 1000), ("new", 1001), ("gone", 1005)]:
        profile = base / "profiles" / f"{key}.profdata"
        if key != "gone":
            profile.write_bytes(b"x")
        record = base / "by-key" / f"{key}.json"
        record.write_text(json.dumps({"key": key, "profdata": {"path": str(profile)}}))
        os.utime(record, (mtime, mtime))
    assert native_pgo.read_manifest("dt2")["key"] == "new"
    assert native_pgo.read_manifest("dn2") is None


# --- the newest profile, the lock and the core errors ------------------------------


def lane_record(tree, name, trained):
    """A by-key record of another key with its own profile file, trained at TRAINED (None: an old record)."""
    profdata = tree / "state" / f"{name}.profdata"
    profdata.write_bytes(b"x")
    record = {"key": name, "profdata": {"path": str(profdata)}}
    if trained is not None:
        record["trained_at"] = trained
    native_pgo.write_json_atomic(native_pgo.by_key_dir() / f"{name}.json", record)
    return record


def test_a_newer_lane_trained_record_beats_the_shared_manifest(tree):
    manifest = json.loads((tree / "state" / "manifest.json").read_text())
    manifest["trained_at"] = 100.0
    (tree / "state" / "manifest.json").write_text(json.dumps(manifest))
    lane_record(tree, "older", 50.0)
    lane_record(tree, "newer", 200.0)
    assert native_pgo.read_manifest()["key"] == "newer"


def test_records_without_a_time_resolve_through_the_manifest_then_by_file_time(tree):
    lane_record(tree, "old", None)
    assert "key" not in native_pgo.read_manifest()
    (tree / "state" / "manifest.json").unlink()
    assert native_pgo.read_manifest()["key"] == "old"


def test_a_failed_locked_metadata_is_one_clear_error(monkeypatch):
    failed = subprocess.CompletedProcess(
        [], 101, "", "error: the lock file needs to be updated but --locked was passed"
    )
    monkeypatch.setattr(subprocess, "run", lambda *a, **k: failed)
    with pytest.raises(SystemExit, match="Cargo.lock is out of date"):
        native_pgo.binary_graph("dn2")


def test_a_missing_generated_core_is_not_a_missing_profile(monkeypatch):
    monkeypatch.setattr(native_pgo, "supported_host", lambda: True)
    monkeypatch.setattr(native_pgo, "second_generated", lambda environ=None: None)
    status, detail = native_pgo.pgo_state({}, "dt2")
    assert status == "no-core"
    with pytest.raises(SystemExit) as raised:
        native_pgo.launch_plan({}, "dt2")
    assert "no profile" not in str(raised.value)
