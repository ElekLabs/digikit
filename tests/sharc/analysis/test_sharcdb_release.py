"""tools/sharc_dev/sharcdb/release.py: a release's database is replaced only by one that is at least
as complete. Over a made-up boot stream, with made-up catalog tables."""

import sqlite3
from contextlib import closing

import pytest
from support.sharc_encode import block as boot_block
from support.sharc_encode import cjump, load, push3c, ret, rframe, store

from tools.sharc_dev import sharc, sharcdb, sharcldr
from tools.sharc_dev.sharcdb import release

BASE_SW = 0x1C1338
OPTIONS = {"name": "synthetic", "min_depth": 1, "blocks": (0,)}


@pytest.fixture
def blob(tmp_path):
    code = (
        cjump(BASE_SW + 0x10)
        + push3c()
        + store(BASE_SW + 3 + 2)
        + ret()
        + load(0, 0)
        + rframe()
    )
    path = tmp_path / "section_7_BLOB.bin"
    path.write_bytes(
        boot_block(0, sharcldr.sw_to_byte(BASE_SW), len(code), payload=code)
    )
    return str(path)


def run(path, sql):
    with closing(sqlite3.connect(path)) as db, db:
        return db.execute(sql).fetchall()


@pytest.fixture
def shared(tmp_path, blob):
    """A current database with a catalog on top."""
    path = str(tmp_path / "shared.sqlite")
    sharcdb.build_database(blob, path, **OPTIONS)
    run(path, "CREATE TABLE function_names (name TEXT)")
    run(path, "INSERT INTO function_names VALUES ('render')")
    return path


def make_stale(path):
    run(path, "UPDATE meta SET value='old' WHERE key='build_input_sha256'")


def names(path):
    return run(path, "SELECT name FROM function_names")


def test_a_current_database_with_a_catalog_is_used_as_it_is(blob, shared, tmp_path):
    database = sharcdb.ReleaseDatabase(shared, str(tmp_path / "private"))
    result = database.analysis(blob, **OPTIONS)
    assert (result["path"], result["skipped"]) == (shared, True)


@pytest.mark.parametrize("force", [False, True])
def test_a_catalog_is_kept_and_the_caller_gets_its_own_analysis(
    blob, shared, tmp_path, force
):
    if not force:
        make_stale(shared)
    database = sharcdb.ReleaseDatabase(shared, str(tmp_path / "private"))
    result = database.analysis(blob, force=force, **OPTIONS)
    assert result["path"] == str(tmp_path / "private" / "synthetic.sqlite")
    assert run(result["path"], "SELECT count(*) FROM functions") == [(1,)]
    assert names(shared) == [("render",)]
    assert database.analysis(blob, **OPTIONS)["skipped"]


def test_a_stale_database_without_a_catalog_is_rebuilt_in_place(blob, tmp_path):
    path = str(tmp_path / "shared.sqlite")
    sharcdb.build_database(blob, path, **OPTIONS)
    make_stale(path)
    result = sharcdb.ReleaseDatabase(path).analysis(blob, **OPTIONS)
    assert (result["path"], result["skipped"]) == (path, False)


def test_the_builder_does_not_replace_a_database_with_a_catalog(blob, shared):
    make_stale(shared)
    with pytest.raises(RuntimeError, match="function_names"):
        sharcdb.build_database(blob, shared, **OPTIONS)
    assert names(shared) == [("render",)]


def test_load_leaves_the_catalog_of_a_stale_shared_database(
    blob, shared, tmp_path, monkeypatch
):
    """The caller that took the catalog away: port_resolve, through sharc.load."""
    sections = tmp_path / "sections" / "synthetic"
    sections.mkdir(parents=True)
    with open(blob, "rb") as stream:
        (sections / "section_7_BLOB.bin").write_bytes(stream.read())
    make_stale(shared)
    monkeypatch.setattr(sharc, "database_path", lambda *_: shared)
    monkeypatch.setattr(release, "PRIVATE_DIR", str(tmp_path / "private"))
    image = sharc.load(
        "synthetic",
        sections_dir=str(tmp_path / "sections"),
        min_depth=1,
        blocks=(0,),
    )
    image.close()
    assert image.db_path == str(tmp_path / "private" / "synthetic.sqlite")
    assert names(shared) == [("render",)]


def test_a_failed_replacement_leaves_the_old_database(shared, tmp_path):
    database = sharcdb.ReleaseDatabase(shared)
    with (
        pytest.raises(RuntimeError),
        database.replacement(str(tmp_path / "no-blob"), name="synthetic") as staged,
    ):
        run(staged, "DELETE FROM function_names")
        raise RuntimeError("late failure")
    assert names(shared) == [("render",)]
    assert not list(tmp_path.glob("shared.sqlite.next-*"))


def test_a_replacement_of_a_stale_database_builds_the_analysis_first(
    blob, shared, monkeypatch
):
    def build(_blob, out, **_):
        run(out, "CREATE TABLE fresh (x)")

    monkeypatch.setattr(release, "is_current", lambda *_: False)
    monkeypatch.setattr(release, "build_database", build)
    with sharcdb.ReleaseDatabase(shared).replacement(blob, name="synthetic") as staged:
        assert staged != shared
    assert run(shared, "SELECT name FROM sqlite_master") == [("fresh",)]
