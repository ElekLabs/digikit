// The log check of the wb commands that talk to a runtime (packages/dk-session/src/log-check.ts, the one rule): the position of the runtime's log is taken
// when the link is up and read on when it is closed. What the log said during the command and since the last command of this target (a device port, or an
// emulator's run directory) is printed one line each on stderr, the events are saved beside the other output of wb (out/runs/device-log/<port>/), and the exit
// code is 1 when the log has an error the command did not expect (`--expect-log KIND`). With `--format json` the report is also one JSON line on stdout
// (`{"event":"log", ...}`). A command that restarts the runtime (`wb run`) says so through `link.logCheck`. Added time: INFO and about three log pages at the start, the same at the end.
import path from 'node:path';
import {
  LogCheck,
  failed,
  mergeReports,
  parseExpect,
  reportLines,
  wallClock,
} from '../../packages/dk-session/src/index.ts';
import { fileLogMemory, saveFullLog } from '../../packages/workbench-core/src/node/log-check-files.ts';
import { errorText } from '../../packages/error-text/src/index.ts';

const slug = (text) =>
  text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
const stamp = () => new Date().toISOString().replace(/[-:]/g, '').slice(0, 15);

/** Where the target of a command keeps the position of its log and its saved events: `memory` (LogMemory) and `dir`. */
export function logPlace(root, opts) {
  const runDir = opts.emu ? path.resolve(root, opts['run-dir'] ?? 'out/native/run') : undefined;
  const dir = path.join(root, 'out/runs/device-log', slug(opts.emu ? `emu-${path.basename(runDir)}` : opts.port));
  return {
    dir,
    memory: fileLogMemory(runDir ? path.join(runDir, 'log-position.json') : path.join(dir, 'position.json')),
  };
}

/**
 * Whether the command `words` gets the log check. `log follow` and `log crash` print the log themselves: the check would print it twice and fail
 * `crash` for finding a crash. They keep the saved position themselves (wb_log_mark.mjs).
 */
export const wantsLogCheck = ([command, sub]) => !(command === 'log' && (sub === 'follow' || sub === 'crash'));

/**
 * Put the log check on LINK: it begins now and ends when `link.close()` runs; `setStatus(1)` is called when the log has an unexpected error.
 * The one rule of the check (packages/dk-session/src/log-check.ts): a failure to READ the log is a note line, never a failed command. `begin` and `end` do not
 * throw for it; the guards below are for the files this tool writes.
 */
export async function checkLog({ link, root, opts, words, setStatus }) {
  let expect;
  try {
    expect = parseExpect(opts['expect-log']);
  } catch (e) {
    console.error(`wb: ${errorText(e)}`);
    process.exit(2);
  }
  const { dir, memory } = logPlace(root, opts);
  const newCheck = (more) =>
    new LogCheck({
      source: link.session,
      memory,
      clock: opts.emu ? link.session.clock : wallClock,
      expect,
      ...more,
    });
  let check = newCheck();
  await check.begin();
  // a command that restarts the runtime has one report per boot
  const earlier = [];
  const printed = new Set();
  link.logCheck = {
    /** The command is about to restart: what the old boot logged is read while it is there. */
    async restarting() {
      const report = await check.end();
      // the safe mode of the old boot is not an error of this command, whose restart ends it
      const own = (f) => !(f.kind === 'SAFE' && f.seq === null);
      const during = { ...report.during, findings: report.during.findings.filter(own) };
      earlier.push({ ...report, during, failing: report.failing.filter(own) });
      check = newCheck();
      await check.begin();
    },
    /** The new boot is up: all it logged belongs to the command, and the debug module the command selected has to be there. */
    async restarted() {
      check = newCheck({ required: true });
      await check.begin({ fromBoot: true });
    },
    /** The command printed the event `seq` of the newest boot itself: the report does not print it again (it still counts). */
    printed: (seq) => printed.add(seq),
  };
  const close = link.close.bind(link);
  link.close = async () => {
    link.close = close;
    try {
      const last = await check.end();
      const findings = last.during.findings.filter((f) => f.seq === null || !printed.has(f.seq));
      const report = [...earlier, { ...last, during: { ...last.during, findings } }].reduce(mergeReports);
      const file = saveFullLog(report, path.join(dir, `${stamp()}-${slug(words.slice(0, 2).join('-'))}.log`));
      const lines = reportLines(report);
      for (const line of lines) console.error(line);
      if (lines.length && file) console.error(`log ${file}`);
      if (opts.format === 'json') {
        const { full: _full, ...facts } = report;
        console.log(JSON.stringify({ event: 'log', ...facts, ...(file ? { file } : {}) }));
      }
      if (failed(report)) {
        console.error(
          `wb: the runtime's log has ${report.failing.length} unexpected error(s); --expect-log KIND names an expected one`,
        );
        setStatus(1);
      }
    } catch (e) {
      console.error(`wb: log: could not report the log: ${errorText(e)}`);
    }
    await close();
  };
}
