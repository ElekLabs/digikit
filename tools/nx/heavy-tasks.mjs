// Decides from the task graph of a run (`nx ... --graph=stdout`) whether the run needs the heavy-run slot: it holds a heavy task
// (tools/nx/test-levels.mjs isHeavyTarget) that no emulator slot bounds. A device task runs behind `emu-slot.mjs`, which bounds
// the emulators itself, so a run of those alone needs no heavy slot. An `nx:noop` task runs nothing: the tasks it depends on are
// tasks of the graph themselves and decide.
import { EMU_SLOT } from './device-tests.mjs';
import { isHeavyTarget } from './test-levels.mjs';

// The graph JSON printed by `--graph=stdout`, from the first line that starts with `{`. Throws when there is none or it does not parse.
export function parseGraph(output) {
  const lines = output.split('\n');
  const start = lines.findIndex((line) => line.startsWith('{'));
  if (start < 0) throw new Error('no JSON in the graph output');
  return JSON.parse(lines.slice(start).join('\n'));
}

const SETUP_COMMANDS = new Set(['rm', 'export', 'cd', 'mkdir']);

// Whether a task command runs behind the emulator slot: the command is split on `&&` and `;`, EMU_SLOT is the last segment (its
// own arguments may follow it), and only `rm`, `export`, `cd` or `mkdir` commands come before it.
export function isEmulatorBounded(command) {
  if (typeof command !== 'string') return false;
  const parts = command.split(/&&|;/).map((part) => part.trim());
  const last = parts.pop();
  if (last !== EMU_SLOT && !last.startsWith(`${EMU_SLOT} `)) return false;
  return parts.every((part) => SETUP_COMMANDS.has(part.split(/\s+/)[0]));
}

// Whether the graph holds a heavy task not bounded by an emulator slot.
export function hasUnboundedHeavyTask(graph) {
  const tasks = Object.values(graph.tasks.tasks);
  return tasks.some(({ target: { project, target } }) => {
    const node = graph.graph.nodes[project];
    const configuration = node?.data?.targets?.[target];
    if (configuration?.executor === 'nx:noop') return false;
    const tags = node?.data?.tags?.includes('rust-cached') ? ['rust-cached'] : [];
    if (!isHeavyTarget(target, tags, [project])) return false;
    return !isEmulatorBounded(configuration?.options?.command);
  });
}
