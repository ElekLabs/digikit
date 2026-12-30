"""Score and path helpers of tools/sharc_dev/sharc_catalog.py, on synthetic inputs."""

import sqlite3
import unittest
from collections import Counter
from contextlib import closing

import pytest

from tools.coldfire import fw
from tools.firmware import artifacts
from tools.firmware import catalog as shared
from tools.sharc_dev import sharc_catalog as sc
from tools.sharc_dev.sharc_cost import cost_evidence, fn_cost


class DspScoreTest(unittest.TestCase):
    def test_score_adds_terms(self) -> None:
        s = sc.dsp_score(1, "strict", ["voice_path", "hot", "helper"], [])
        self.assertAlmostEqual(s, 4 + 2 + 1.5 + 1 + 0.5)

    def test_path_tags_count_once(self) -> None:
        s = sc.dsp_score(0, None, ["voice_path", "master_path", "frame_path"], [])
        self.assertAlmostEqual(s, 1.5)

    def test_weak_pair_and_anchored(self) -> None:
        self.assertAlmostEqual(sc.dsp_score(0, "shape", ["near"], []), 0)
        self.assertAlmostEqual(
            sc.dsp_score(0, None, ["anchor"], ["dsp.fx.fn.send"]), -3
        )


class AnchorSwTest(unittest.TestCase):
    def test_pm_wins(self) -> None:
        a = {"addr": 0x283840F6, "pm": 0x1C207B, "kind": "code"}
        self.assertEqual(sc.anchor_sw(a), 0x1C207B)

    def test_linked_address_and_value_source(self) -> None:
        self.assertEqual(sc.anchor_sw({"addr": 0x283840F6, "kind": "code"}), 0x1C207B)
        v = {"addr": 0x254778, "src": 0x28384356, "kind": "value"}
        self.assertEqual(sc.anchor_sw(v), 0x1C21AB)
        self.assertIsNone(sc.anchor_sw({"addr": 0x254778, "kind": "code"}))


class RoleTest(unittest.TestCase):
    def test_roles(self) -> None:
        self.assertEqual(
            sc.dsp_role("driver/peripheral", True, True, True, False), "io"
        )
        self.assertEqual(sc.dsp_role("", True, False, False, False), "voice")
        self.assertEqual(sc.dsp_role("", False, True, False, False), "master/fx")
        self.assertEqual(sc.dsp_role("", True, True, False, False), "util")
        self.assertEqual(sc.dsp_role("", False, False, True, False), "frame")
        self.assertEqual(sc.dsp_role("", False, False, False, False), "other")
        self.assertEqual(sc.dsp_role("", True, True, False, True), "voice")


def inventory(extra: tuple[int, ...] = ()) -> sc.DspImg:
    """The three DT2 roots, one function they call, and `extra` functions that nothing puts on a path."""
    roots = sc.DSP_ROOTS["dt2-1.17"]
    d = sc.DspImg()
    called = 0x10
    d.fn = {
        entry: (entry + 4, 2, "", "") for entry in (*roots.values(), called, *extra)
    }
    d.starts = sorted(d.fn)
    d.callees = {roots["voice"]: [called]}
    d.callers = {called: {roots["voice"]}}
    d.callee_n = {roots["voice"]: Counter({called: 1})}
    for a, b in zip(extra[::2], extra[1::2], strict=False):
        d.callee_n[a] = Counter({b: 1})
    return d


def rows_of(d: sc.DspImg) -> list[dict]:
    return sc.dsp_rows("dt2-1.17", d, None, {}, None, Counter())


def test_every_function_has_a_row_and_candidates_have_reasons() -> None:
    rows = rows_of(inventory((0x100, 0x200, 0x300)))
    by_addr = {r["addr"]: r for r in rows}
    assert sorted(by_addr) == sorted(inventory((0x100, 0x200, 0x300)).starts)
    assert by_addr[0x10]["candidate"] == 1
    assert by_addr[0x10]["tags"] == "voice_path"
    assert (by_addr[0x300]["candidate"], by_addr[0x300]["tags"]) == (0, "")


def test_other_functions_do_not_move_the_groups_of_the_candidates() -> None:
    d = sc.DspImg()
    # Two rings of candidates and two of other functions, with one call from the second kind into the first.
    rings = [list(range(base, base + 4)) for base in (0x10, 0x20, 0x100, 0x200)]
    d.callee_n = {
        a: Counter({ring[(i + 1) % 4]: 1}) for ring in rings for i, a in enumerate(ring)
    }
    d.callee_n[0x100][0x10] += 1
    candidates = rings[0] + rings[1]

    d.starts = candidates
    alone = sc.dsp_groups(d, candidates)
    d.starts = [a for ring in rings for a in ring] + [0x300]
    mixed = sc.dsp_groups(d, candidates)

    assert max(alone.values()) >= 0
    assert {a: mixed[a] for a in alone} == alone
    assert min(mixed[a] for a in rings[2] + rings[3] if mixed[a] >= 0) > max(
        alone.values()
    )
    assert mixed[0x300] == -2
    d.starts = [*d.starts, 0x400]
    assert sc.dsp_groups(d, [*candidates, 0x400])[0x400] == -1
    d.starts = d.starts[:-1]
    assert mixed == sc.dsp_groups(d, candidates)


def test_fw_catalog_ungrouped_candidates_exclude_the_others(
    tmp_path, monkeypatch
) -> None:
    monkeypatch.setattr(artifacts, "OUTPUT_ROOT", tmp_path)
    path = artifacts.FirmwareArtifacts("dt2-1.17", "sharc").database
    path.parent.mkdir(parents=True)
    rows = rows_of(inventory((0x100,)))
    with closing(sqlite3.connect(path)) as db, db:
        shared._write_table(db, "catalog", sc.CATALOG_COLUMNS, rows)
        groups = shared.catalog_group_rows(rows, "role", "label")
        shared._write_table(db, "catalog_groups", shared.GROUP_COLUMNS, groups)

    def listed(group: int) -> list[str]:
        out = fw.cmd_catalog("dt2-1.17", "", None, 30, False, group=group, cpu="sharc")
        return [line.split()[0] for line in out[1:]]

    assert "000100" not in listed(-1)
    assert listed(-2) == ["000100"]


@pytest.mark.parametrize("stored", [True, False])
def test_fw_catalog_lists_candidates_unless_all(tmp_path, monkeypatch, stored) -> None:
    monkeypatch.setattr(artifacts, "OUTPUT_ROOT", tmp_path)
    path = artifacts.FirmwareArtifacts("dt2-1.17", "sharc").database
    path.parent.mkdir(parents=True)
    columns = [c for c in sc.CATALOG_COLUMNS if stored or c[0] != "candidate"]
    rows = rows_of(inventory((0x100,)))
    with closing(sqlite3.connect(path)) as db, db:
        shared._write_table(db, "catalog", columns, rows)

    def total(every: bool) -> str:
        return fw.cmd_catalog(
            "dt2-1.17", "", None, 30, False, cpu="sharc", every=every
        )[0]

    # A database from before the column holds only candidates, so it lists all of its rows.
    assert ("4 rows match" if stored else "5 rows match") in total(False)
    assert "5 rows match" in total(True)


def test_recursive_cost_exposes_unresolved_callee_edges() -> None:
    db = sqlite3.connect(":memory:")
    db.executescript("""
        CREATE TABLE insn (image, function_sw, aligned, sw, form, fields, width);
        CREATE TABLE mem_access (image, sw, direction, space);
        CREATE TABLE edges (image, from_function, from_sw, to_sw, kind, to_function, cond);
        INSERT INTO insn VALUES ('fixture', 16, 1, 16, 'none', '{}', 6);
        INSERT INTO insn VALUES ('fixture', 32, 1, 32, 'none', '{}', 6);
        INSERT INTO edges VALUES ('fixture', 16, 16, 32, 'call', 32, NULL);
        INSERT INTO edges VALUES ('fixture', 32, 32, NULL, 'indirect', NULL, NULL);
    """)
    try:
        evidence = cost_evidence(fn_cost(db, "fixture", 16), follow_calls=True)
        assert evidence["self"] == "1" and evidence["total"] == "2"
        assert evidence["unknown_calls"] == 0
        assert "0x20: 1 unresolved calls or jumps excluded" in evidence["notes"]
    finally:
        db.close()


def test_the_targets_of_one_table_call_are_alternatives_in_the_cost() -> None:
    db = sqlite3.connect(":memory:")
    db.executescript("""
        CREATE TABLE insn (image, function_sw, aligned, sw, form, fields, width);
        CREATE TABLE mem_access (image, sw, direction, space);
        CREATE TABLE edges (image, from_function, from_sw, to_sw, kind, to_function, cond);
        INSERT INTO insn VALUES ('fixture', 16, 1, 16, 'none', '{}', 6);
        INSERT INTO insn VALUES ('fixture', 32, 1, 32, 'none', '{}', 6);
        INSERT INTO insn VALUES ('fixture', 48, 1, 48, 'none', '{}', 6);
        INSERT INTO insn VALUES ('fixture', 48, 1, 49, 'none', '{}', 6);
        INSERT INTO edges VALUES ('fixture', 16, 16, 32, 'call', 32, NULL);
        INSERT INTO edges VALUES ('fixture', 16, 16, 48, 'call', 48, NULL);
    """)
    try:
        cost = fn_cost(db, "fixture", 16)
        assert str(cost.total) == "3"  # itself and the larger of the two
        assert cost.choices == {0: (2, False), 1: (2, True)}
        assert any("one of 2 table targets" in n for n in cost.notes)
    finally:
        db.close()


def test_a_build_without_the_coldfire_side_reports_one_line(monkeypatch) -> None:
    def missing(image: str):
        raise sc.sharc_params.MissingInput("no ColdFire database")

    monkeypatch.setattr(sc.sharc_params, "frame_table", missing)
    lines: list[str] = []
    assert sc.frame_table_or_none("dt2-1.17", lines.append) is None
    assert lines == ["dt2-1.17: no parameter table: no ColdFire database"]
    with closing(sqlite3.connect(":memory:")) as db:
        db.execute("CREATE TABLE frame_params (old)")
        sc.sharc_params.write(db, "dt2-1.17", None, 0, set())
        assert db.execute("SELECT name FROM sqlite_master").fetchall() == []


def test_a_failed_publish_leaves_the_old_database_and_files(
    tmp_path, monkeypatch
) -> None:
    database = tmp_path / "db.sqlite"
    with closing(sqlite3.connect(database)) as db, db:
        db.execute("CREATE TABLE catalog (old)")
    monkeypatch.setattr(sc, "database_path", lambda *_: str(database))
    out = tmp_path / "exports"
    out.mkdir()
    old_file = out / "dt2-1.17-dsp-catalog.tsv"
    old_file.write_text("old")

    def fail(*_args) -> None:
        raise RuntimeError("late failure")

    monkeypatch.setattr(sc.sharc_jumps, "write", lambda *_: None)
    monkeypatch.setattr(sc, "write_function_index", fail)
    d = inventory()
    analysis = sc.Analysis(0, None, set(), [])
    final = artifacts.FirmwareArtifacts("dt2-1.17", "sharc").catalog_exports(str(out))
    with pytest.raises(RuntimeError), sc.staged_exports(final) as exports:
        sc.publish("dt2-1.17", None, d, {}, rows_of(d), {}, analysis, exports)
    with closing(sqlite3.connect(database)) as db:
        columns = [r[1] for r in db.execute("PRAGMA table_info(catalog)")]
    assert columns == ["old"]
    assert [p.name for p in out.iterdir()] == [old_file.name]
    assert old_file.read_text() == "old"


def paired_databases(tmp_path, monkeypatch) -> dict[str, str]:
    """Two releases whose databases hold each other's catalog, and no blobs to build from."""
    paths = {}
    for image, peer in (("dt2-1.17", "dn2-1.12"), ("dn2-1.12", "dt2-1.17")):
        paths[image] = str(tmp_path / f"{image}.sqlite")
        with closing(sqlite3.connect(paths[image])) as db, db:
            db.execute("CREATE TABLE function_index_meta (key TEXT, value TEXT)")
            db.execute(
                "INSERT INTO function_index_meta VALUES ('pair_image', ?)", (peer,)
            )
    monkeypatch.setattr(sc, "database_path", lambda image, *_: paths[image])
    monkeypatch.setattr(sc, "blob_path", lambda _: str(tmp_path / "no-blob"))
    return paths


def test_a_catalog_that_fails_on_the_second_image_replaces_nothing(
    tmp_path, monkeypatch
) -> None:
    paths = paired_databases(tmp_path, monkeypatch)
    out = tmp_path / "exports"
    out.mkdir()
    old_files = []
    for image, path in paths.items():
        with closing(sqlite3.connect(path)) as db, db:
            db.execute("CREATE TABLE catalog (old)")
        final = artifacts.FirmwareArtifacts(image, "sharc").catalog_exports(str(out))
        for file in final:
            file.write_text("old")
            old_files.append(file.name)
    d = inventory()
    rows = rows_of(d)
    published = []

    def index(image, *_args) -> None:
        published.append(image)
        if len(published) == 2:
            raise RuntimeError("second image failed")

    # The facts that need a real image are made up; catalog() and publish() run as they are.
    analysis = sc.Analysis(0, None, set(), [])
    monkeypatch.setattr(sc, "analyse", lambda *_: analysis)
    monkeypatch.setattr(sc, "collect_dsp", lambda *_: d)
    monkeypatch.setattr(sc, "observed_rows", lambda *_: [])
    monkeypatch.setattr(sc, "dsp_names", lambda *_: {})
    monkeypatch.setattr(sc, "pair_up", lambda *_: {})
    monkeypatch.setattr(sc, "old_groups", lambda _: None)
    monkeypatch.setattr(sc, "dsp_rows", lambda *_: rows)
    monkeypatch.setattr(sc.sharc_jumps, "write", lambda *_: None)
    monkeypatch.setattr(sc.reader_content, "publish", lambda _: None)
    monkeypatch.setattr(sc, "write_function_index", index)

    with pytest.raises(RuntimeError, match="second image failed"):
        sc.catalog("dt2-1.17", "dn2-1.12", str(out), report=lambda _: None)

    assert published == ["dt2-1.17", "dn2-1.12"]
    for path in paths.values():
        with closing(sqlite3.connect(path)) as db:
            columns = [r[1] for r in db.execute("PRAGMA table_info(catalog)")]
        assert columns == ["old"]
    assert sorted(p.name for p in out.iterdir()) == sorted(old_files)
    assert {(out / name).read_text() for name in old_files} == {"old"}
    assert not list(tmp_path.glob("*.next-*"))


def test_a_paired_catalog_is_not_replaced_by_one_image_alone(
    tmp_path, monkeypatch
) -> None:
    paired_databases(tmp_path, monkeypatch)
    lines: list[str] = []
    assert sc.catalog("dt2-1.17", report=lines.append) == 2
    assert lines == ["dt2-1.17 is paired with dn2-1.12: name it too"]


if __name__ == "__main__":
    unittest.main()
