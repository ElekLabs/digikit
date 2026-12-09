"""py_select: which Python tests an edit selects."""

from pathlib import Path

import pytest

from tools.devtools import py_select
from tools.devtools.test_outcomes import SLOW_SKIP_REASON


def helper_with_tests() -> str:
    """A helper (not a test file) of some module's own tests/ directory that has test_*.py files beside it."""
    for f in py_select.module_test_files():
        if py_select.is_module_test_helper(f) and list(
            (py_select.ROOT / f).parent.glob("test_*.py")
        ):
            return f
    pytest.skip("no module has both a test helper and tests")


def test_a_helper_in_a_modules_tests_directory_selects_that_modules_tests():
    helper = helper_with_tests()
    got = dict(py_select.python_test_plan([helper], False))
    for t in (py_select.ROOT / helper).parent.glob("test_*.py"):
        assert got[t.relative_to(py_select.ROOT).as_posix()] == "module-source"


def test_a_helper_edit_selects_only_its_own_module():
    helper = helper_with_tests()
    own = Path(helper).parent.as_posix()
    got = dict(py_select.python_test_plan([helper], False))
    assert [
        p for p, why in got.items() if why == "module-source" and not p.startswith(own)
    ] == []


def test_a_level_keeps_the_files_that_belong_to_it(tmp_path, monkeypatch):
    (tmp_path / "t").mkdir()
    (tmp_path / "t/test_all.py").write_text(
        "import pytest\npytestmark = [\n    pytest.mark.skipif(False, reason='x'),\n"
        "    pytest.mark.integration,\n]\n"
    )
    (tmp_path / "t/test_some.py").write_text(
        "import pytest\n\n\n@pytest.mark.integration\ndef test_a():\n    pass\n"
    )
    (tmp_path / "t/test_none.py").write_text("def test_a():\n    pass\n")
    monkeypatch.setattr(py_select, "ROOT", tmp_path)
    files = ["t/test_all.py", "t/test_some.py", "t/test_none.py", "t"]
    assert py_select.level_tests(files, "test") == [
        "t/test_some.py",
        "t/test_none.py",
    ]
    assert py_select.level_tests(files, "integration") == [
        "t/test_all.py",
        "t/test_some.py",
    ]


def selection_run(tmp_path, passed: int, skips: list[str]):
    """An out dir as `test_outcomes run` writes it: PASSED passing tests and one skipped test per reason."""
    (tmp_path / "summary.tsv").write_text(
        f"file\tstatus\trc\tseconds\tpassed\tfailed\tskipped\terrors\nt.py\tOK\t0\t0.1\t{passed}\t0\t{len(skips)}\t0\n"
    )
    cases = "<testcase name='ok'/>" * passed + "".join(
        f"<testcase name='s{i}'><skipped message='{why}'/></testcase>"
        for i, why in enumerate(skips)
    )
    (tmp_path / "all.xml").write_text(
        f"<testsuites><testsuite name='t.py'>{cases}</testsuite></testsuites>"
    )
    return tmp_path


def test_a_selection_of_only_opted_out_tests_has_nothing_to_run(tmp_path):
    out = selection_run(tmp_path, 0, [SLOW_SKIP_REASON] * 2)
    assert py_select.python_tests_passed(out) is None


def test_a_selection_that_passed_nothing_for_another_reason_fails(tmp_path):
    out = selection_run(tmp_path, 0, [SLOW_SKIP_REASON, "needs out/ data"])
    assert py_select.python_tests_passed(out) is not None
    assert py_select.python_tests_passed(selection_run(tmp_path, 0, [])) is not None
