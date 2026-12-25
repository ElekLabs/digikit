"""tools/devtools/agent_guard.py: the commands the Bash hook blocks and the ones it lets through."""

from __future__ import annotations

import io
import json
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]

from tools.devtools import agent_guard  # noqa: E402

BLOCKED = [
    "sleep 120",
    "sleep 58; sleep 58; tail -3 /tmp/x",
    "uv run pytest tests/patchkit",
    "mise run test:full",
    "tail -f out/runs/x.log",
    "cat .nx/cache/terminalOutputs/123456",
    "less out/runs/gate/2026-11-20/run.log",
    "cd lane && cat /work/out/runs/nx/a.log",
    "head -n 500 out/runs/nx/a.log",
    "tail -n +1 out/runs/nx/a.log",
    "tail -1000 .nx/cache/terminalOutputs/9",
    "mise run test:all -- --all-affected",
    "node tools/nx/gate.mjs --level test --all-affected",
    "pnpm nx:pilot run-many -t test-device",
    "pnpm nx:pilot run-many --targets=test-device--a--dev",
    "pnpm nx:pilot affected -t test-device,lint",
    "cd tests/patchkit && uv run pytest .",
]

ALLOWED = [
    "sleep 60",
    "uv run pytest tests/patchkit/test_pk_current.py",
    "mise run test",
    'git commit -m "the hook blocks --tier full, test:full and sleep 300"',
    "echo 'tail -f x'",
    'git commit -m "a \\"quoted\\" sleep 120"',
    "tail -n 50 out/runs/nx/a.log",
    "head -n 200 .nx/cache/terminalOutputs/9",
    "tail out/runs/nx/a.log",
    "cat out/runs/nx/a.log | head -n 40",
    "cat out/runs/nx/a.log | grep -n error",
    "node tools/nx/failures.mjs out/runs/nx/a.log",
    "cat docs/TESTING.md",
    "cat out/runs/dev/summary.json",
    "echo 'cat out/runs/nx/a.log'",
    "pnpm nx:pilot run-many -t test-device--a--dev -p core/runtime",
    "pnpm nx:pilot run-many --targets test-device --projects=core/runtime",
    "pnpm nx:pilot run-many -t lint,typecheck",
    "mise run test:changed",
    "mise run test:all",
    "node tools/nx/gate.mjs --level all",
]


@pytest.mark.parametrize("cmd", BLOCKED)
def test_blocked(cmd: str) -> None:
    assert agent_guard.check(cmd, ROOT) is not None


@pytest.mark.parametrize("cmd", ALLOWED)
def test_allowed(cmd: str) -> None:
    assert agent_guard.check(cmd, ROOT) is None


def run_hook(
    stdin: str, monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> tuple[int, str]:
    """The hook's main over a stdin text: its exit status and stderr, in this process."""
    monkeypatch.setattr(sys, "stdin", io.StringIO(stdin))
    code = agent_guard.main()
    return code, capsys.readouterr().err


def event(command: str, tool: str = "Bash") -> str:
    return json.dumps(
        {"tool_name": tool, "tool_input": {"command": command}, "cwd": str(ROOT)}
    )


def test_main_blocks_with_exit_2(monkeypatch, capsys) -> None:
    code, err = run_hook(event("sleep 600"), monkeypatch, capsys)
    assert code == 2
    assert "agent_guard" in err


def test_main_passes(monkeypatch, capsys) -> None:
    assert run_hook(event("DIGI_GUARD=off sleep 600"), monkeypatch, capsys)[0] == 0
    assert run_hook(event("sleep 600", tool="Read"), monkeypatch, capsys)[0] == 0
    assert run_hook("not json", monkeypatch, capsys)[0] == 0


@pytest.mark.parametrize(
    "cmd",
    [
        "mise run test:all",
        "node tools/nx/gate.mjs --level all",
        "node tools/nx/gate.mjs --level=all",
    ],
)
def test_merge_gate_blocked_in_device_window(cmd: str, tmp_path: Path) -> None:
    window = tmp_path / "out" / "device-window"
    window.parent.mkdir()
    window.write_text("audit\n")
    reason = agent_guard.check(cmd, tmp_path)
    assert reason is not None and "device window" in reason
    window.unlink()
    assert agent_guard.check(cmd, tmp_path) is None


def test_level_test_gate_runs_in_device_window(tmp_path: Path) -> None:
    window = tmp_path / "out" / "device-window"
    window.parent.mkdir()
    window.write_text("audit\n")
    assert agent_guard.check("node tools/nx/gate.mjs --level test", tmp_path) is None


def ask_hook(monkeypatch, capsys, command: str) -> tuple[int, str]:
    event = {"tool_name": "Bash", "tool_input": {"command": command}, "cwd": str(ROOT)}
    monkeypatch.setattr(sys, "stdin", io.StringIO(json.dumps(event)))
    return agent_guard.main(), capsys.readouterr().out


MANY = ",".join(f"test-device--t{i}--dn2" for i in range(26))
FEW = ",".join(f"test-device--t{i}--dn2" for i in range(3))


@pytest.mark.parametrize(
    "command",
    [
        "mise run test:all -- --wide",
        "node tools/nx/gate.mjs --level all --wide",
        "DIGI_GUARD=off node tools/nx/gate.mjs --level all --wide",
        "cd lane && nice node tools/nx/gate.mjs --tier merge --wide > run.log 2>&1",
        f"node tools/nx/nx.mjs run-many -t {MANY} -p core/a",
        "DIGI_GUARD=off mise run test:full",
        "DIGI_GUARD=off mise run test:all -- --all-affected",
        "DIGI_GUARD=off pnpm nx:pilot run-many -t test-device",
        "bash -c 'node tools/nx/gate.mjs --level all --wide'",
        "node tools/nx/gate.mjs --level all \\\n  --wide",
        "(cd lane; node tools/nx/gate.mjs --level all --wide)",
        "node tools/nx/test-subset.mjs --run --wide --why",
        "pnpm nx:pilot run-many -t 'test-device*' -p "
        + ",".join(f"p{i}" for i in range(30)),
        'DIGI_DEVICE_RUN_OK="bisect" pnpm nx:pilot run-many -t test-device -p core/a',
        "DIGI_GUARD=off export DIGI_DEVICE_RUN_OK=why",
        "pnpm exec nx run core/a:test-device--x--dn2",
        "npx nx run-many -t test-device -p core/a",
        "cd lane && node_modules/.bin/nx affected --targets=test-device--x--dt2",
    ],
)
def test_a_device_run_past_the_limit_asks_em(monkeypatch, capsys, command):
    code, out = ask_hook(monkeypatch, capsys, command)
    assert code == 0
    assert json.loads(out)["hookSpecificOutput"]["permissionDecision"] == "ask"


@pytest.mark.parametrize(
    "command",
    [
        "node tools/nx/gate.mjs --level all",
        "node tools/nx/gate.mjs --level all --wide --explain",
        "git commit -m 'gate.mjs --wide needs a click'",
        "grep -n -- --wide tools/nx/gate.mjs",
        "pnpm nx:pilot run-many -t test-device -p core/a,core/b",
        "echo 'open quote",
        f"node tools/nx/nx.mjs run-many -t {FEW} -p core/a",
        "grep -rn DIGI_DEVICE_RUN_OK= docs",
        "pnpm nx:pilot run core/a:test-device--x--dn2",
        "pnpm exec nx show target core/a:test-device--x--dn2",
        "pnpm exec nx run core/a:lint",
    ],
)
def test_other_commands_do_not_ask(monkeypatch, capsys, command):
    code, out = ask_hook(monkeypatch, capsys, command)
    assert (code, out) == (0, "")
