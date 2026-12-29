// A Claude Code PreToolUse hook for the Bash tool: blocks the commands that cost agents the most time. guard-rules.mjs decides.
//
// Blocked (docs/TESTING.md, AGENTS.md "Checks"): pytest on a test directory, `--tier full`, `test:full`, `--all-affected`, a
// `test-device` target of `run-many` or `affected` without `-p` projects, the merge gate (`test:all`, `gate.mjs --level all`) while
// `out/device-window` exists, `sleep` that adds up to over 60 s, `tail -f`, and reading a whole Nx terminal output or run log
// (`cat`, `less`, `more`, `head` or `tail` of over 200 lines of `.nx/cache/terminalOutputs/*` or `out/runs/**/*.log`). A command
// that starts with `DIGI_GUARD=off ` passes (the coordinator, deliberately). Registered in .claude/settings.json. Node built-ins
// only: it runs in a checkout without node_modules.
//
// The hook reads one JSON object from stdin. Exit 2 with a reason on stderr blocks the command; exit 0 lets it run. Malformed
// input and an error of the hook never block (a hook bug must not stop work).
// A device run past the fan-out limit (`--wide`, or that many device targets by name), one that sets `DIGI_DEVICE_RUN_OK` and one
// that starts Nx itself with a test-device target are not blocked but ask Em, in every permission mode, and `DIGI_GUARD=off` does
// not lift it: the answer is the "ask" decision on stdout.
// Text inside quotes (commit messages, echo) is not checked; `bash -c '...'` is therefore not checked either.
import { answer } from './guard-rules.mjs';
import { readStdin } from './hook-input.mjs';

try {
  const { code, stdout, stderr } = answer(await readStdin());
  if (stdout) process.stdout.write(stdout);
  if (stderr) process.stderr.write(stderr);
  process.exitCode = code;
} catch (error) {
  process.stderr.write(`agent_guard: the guard failed, the command runs unchecked: ${error.message}\n`);
  process.exitCode = 0;
}
