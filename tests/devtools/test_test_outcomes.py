"""Tests for tools/devtools/test_outcomes.py (no firmware needed)."""

from __future__ import annotations

import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

from tools.devtools import test_outcomes  # noqa: E402


def case(classname: str, name: str, child: str = "") -> str:
    if not child:
        return f'<testcase classname="{classname}" name="{name}"/>'
    return f'<testcase classname="{classname}" name="{name}">{child}</testcase>'


def skip(message: str) -> str:
    return f'<skipped message="{message}">x</skipped>'


class OutcomesTest(unittest.TestCase):
    def run_cmp(self, before: list[str], after: list[str], *extra: str) -> int:
        with TemporaryDirectory() as tmp:
            paths = []
            for label, cases in (("b", before), ("a", after)):
                p = Path(tmp) / f"{label}.xml"
                body = "".join(cases)
                p.write_text(f"<testsuites><testsuite>{body}</testsuite></testsuites>")
                paths.append(str(p))
            return test_outcomes.main([*paths, *extra])

    def test_same(self) -> None:
        cases = [case("tests.test_a.T", "test_x"), case("tests.test_a", "test_y")]
        self.assertEqual(self.run_cmp(cases, cases), 0)

    def test_passed_to_skipped(self) -> None:
        b = [case("tests.test_a", "test_x")]
        a = [case("tests.test_a", "test_x", skip("tests/test_a.py:1: no"))]
        self.assertEqual(self.run_cmp(b, a), 1)

    def test_rename(self) -> None:
        b = [case("tests.test_a.T", "test_x")]
        a = [case("tests.sharc.test_a.T", "test_x")]
        self.assertEqual(self.run_cmp(b, a), 1)
        rename = "tests/test_a.py=tests/sharc/test_a.py"
        self.assertEqual(self.run_cmp(b, a, "--rename", rename), 0)

    def test_skip_prefix_ignored(self) -> None:
        b = [case("tests.test_a", "test_x", skip("tests/test_a.py:42: no image"))]
        a = [case("tests.test_a", "test_x", skip("tests/s/test_a.py:7: no image"))]
        self.assertEqual(self.run_cmp(b, a), 0)

    def test_reason_change(self) -> None:
        b = [case("tests.test_a", "test_x", skip("tests/test_a.py:42: no image"))]
        a = [case("tests.test_a", "test_x", skip("tests/test_a.py:42: bad path"))]
        self.assertEqual(self.run_cmp(b, a), 1)

    def test_missing(self) -> None:
        b = [case("tests.test_a", "test_x"), case("tests.test_a", "test_y")]
        a = [case("tests.test_a", "test_x")]
        self.assertEqual(self.run_cmp(b, a), 1)

    def test_allow_new(self) -> None:
        b = [case("tests.test_a", "test_x")]
        a = [*b, case("tests.test_a", "test_new")]
        self.assertEqual(self.run_cmp(b, a), 1)
        self.assertEqual(self.run_cmp(b, a, "--allow-new"), 0)

    def test_error_wins(self) -> None:
        b = [case("tests.test_a", "test_x")]
        a = [case("tests.test_a", "test_x", "<error message='m'/>")]
        self.assertEqual(self.run_cmp(b, a), 1)

    def test_split_class_change(self) -> None:
        b = [case("tests.test_a.TraceTest", n) for n in ("test_a", "test_b")]
        a = [
            case("tests.test_n1.AClass", "test_a"),
            case("tests.test_n2.BClass", "test_b"),
        ]
        split = "tests/test_a.py=tests/test_n1.py,tests/test_n2.py"
        self.assertEqual(self.run_cmp(b, a), 1)
        self.assertEqual(self.run_cmp(b, a, "--split", split), 0)

    def test_split_missing(self) -> None:
        b = [case("tests.test_a.TraceTest", n) for n in ("test_a", "test_b")]
        a = [case("tests.test_n1.AClass", "test_a")]
        split = "tests/test_a.py=tests/test_n1.py,tests/test_n2.py"
        self.assertEqual(self.run_cmp(b, a, "--split", split), 1)

    def test_split_duplicate_name_by_class(self) -> None:
        y = case("tests.test_n2.Y", "test_d", skip("s"))
        b = [
            case("tests.test_a.X", "test_d"),
            case("tests.test_a.Y", "test_d", skip("s")),
        ]
        a = [y, case("tests.test_n1.X", "test_d")]
        split = "tests/test_a.py=tests/test_n1.py,tests/test_n2.py"
        self.assertEqual(self.run_cmp(b, a, "--split", split), 0)
        a2 = [case("tests.test_n1.Z", "test_d"), y]
        self.assertEqual(self.run_cmp(b, a2, "--split", split), 1)

    def test_unreadable(self) -> None:
        self.assertEqual(test_outcomes.main(["/nonexistent/a", "/nonexistent/b"]), 2)


class RunModeTest(unittest.TestCase):
    def test_slug_and_dotted(self) -> None:
        self.assertEqual(
            test_outcomes.slug_of("tests/sharc/test_a.py"), "tests__sharc__test_a"
        )
        self.assertEqual(
            test_outcomes.dotted_of("tests/sharc/test_a.py"), "tests.sharc.test_a"
        )

    def test_expand_skips_support(self) -> None:
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            for rel in ("tests/test_b.py", "tests/test_a.py", "tests/x/test_c.py",
                        "tests/support/test_s.py", "tests/helper.py"):  # fmt: skip
                (root / rel).parent.mkdir(parents=True, exist_ok=True)
                (root / rel).write_text("")
            got = test_outcomes.expand_paths(root, ["tests", "tests/test_a.py"])
            self.assertEqual(
                got, ["tests/test_a.py", "tests/test_b.py", "tests/x/test_c.py"]
            )

    def test_reports_classify_each_record(self) -> None:
        """What a run records per file, over hand-made records (no pytest child, no clock)."""
        with TemporaryDirectory() as tmp:
            out = Path(tmp)

            def record(rel: str, status: str, rc: int, cases: list[str]) -> dict:
                xml = out / f"{rel}.xml"
                xml.write_text(
                    f"<testsuites><testsuite>{''.join(cases)}</testsuite></testsuites>"
                )
                cnt = test_outcomes.xml_counts(xml) if status == "OK" else None
                return {"file": rel, "status": status, "rc": rc, "seconds": 1.0,
                        "counts": cnt, "xml": xml}  # fmt: skip

            records = [
                record("test_ok.py", "OK", 0, [case("test_ok", "test_a")]),
                record(
                    "test_skip.py", "OK", 0, [case("test_skip", "test_s", skip("no"))]
                ),
                record(
                    "test_bad.py", "OK", 1, [case("test_bad", "test_b", "<failure/>")]
                ),
                record("test_hang.py", "TIMEOUT", -15, []),
                record("test_nofile.py", "NO-XML", 4, []),
                record("test_exit4.py", "OK", 4, []),
            ]
            bad = test_outcomes.write_reports(out, records, timeout=2)
            self.assertEqual(
                bad, ["test_bad.py", "test_exit4.py", "test_hang.py", "test_nofile.py"]
            )
            res = test_outcomes.read_outcomes(out / "all.xml")
            self.assertEqual(res[("test_ok.py", "::test_a")][0], "passed")
            self.assertEqual(res[("test_skip.py", "::test_s")][0], "skipped")
            self.assertEqual(res[("test_bad.py", "::test_b")][0], "failed")
            self.assertNotIn(
                ("test_bad.py", "::__file__"), res
            )  # the failed case says it already
            for rel in ("test_hang.py", "test_nofile.py", "test_exit4.py"):
                self.assertEqual(res[(rel, "::__file__")][0], "error")
            text = (out / "all.xml").read_text()
            self.assertIn("TIMEOUT after 2 s", text)
            self.assertIn("NO-XML rc=4", text)
            self.assertIn("exit code 4 without reported failed/error cases", text)
            self.assertEqual(test_outcomes.main([str(out / "all.xml")] * 2), 0)


if __name__ == "__main__":
    unittest.main()
