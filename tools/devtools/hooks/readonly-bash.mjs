// Fail-closed Bash policy for read-only agents: the PreToolUse hook of the read-only project agents (.claude/agents/).
// readonly-policy.mjs decides.
//
// Default profile (reviewer): read-only Git commands (including `git grep`) and the read-only Nx graph queries
// `pnpm nx:pilot show target|project|projects ...` (`--check PATH` answers whether a file is a target input).
// `--profile architect`: the same, plus the read-only firmware query CLI `uv run python -m tools.coldfire.fw SUBCOMMAND ...`.
//
// Exit 0 allows, exit 2 refuses. Claude Code lets a command run after any other status, so the hook command ends in `|| exit 2`:
// a missing node or a file that does not load refuses too. Node built-ins only.
import { readStdin } from './hook-input.mjs';
import { answer } from './readonly-policy.mjs';

process.exitCode = 2;
const { code, stdout, stderr } = await answer(process.argv.slice(2), readStdin);
if (stdout) process.stdout.write(stdout);
if (stderr) process.stderr.write(stderr);
process.exitCode = code;
