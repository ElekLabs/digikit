// The log check of the wb commands that talk to a runtime (packages/dk-session/src/log-check.ts, the one rule): the position of the runtime's log is taken
// when the link is up and read on when it is closed. What the log said during the command and since the last command of this target (a device port, or an
// emulator's run directory) is printed one line each on stderr, the events are saved beside the other output of wb (out/runs/device-log/<port>/), and the exit
// code is 1 when the log has an error the command did not expect (`--expect-log KIND`). With `--format json` the report is also one JSON line on stdout
// (`{"event":"log", ...}`). Added time: INFO and about three log pages at the start, the same at the end.
import path from 'node:path';
import { LogCheck, failed, parseExpect, reportLines, wallClock } from '../../packages/dk-session/src/index.ts';
import { fileLogMemory, saveFullLog } from '../../packages/workbench-core/src/node/log-check-files.ts';
import { errorText } from '../../packages/error-text/src/index.ts';

const slug = (text) =>
  text
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '');
const stamp = () => new Date().toISOString().replace(/[-:]/g, '').slice(0, 15);

/**
 * Put the log check on LINK: it begins now and ends when `link.close()` runs; `setStatus(1)` is called when the log has an unexpected error.
 * A failure of the check itself is a line on stderr and never changes the command's result.
 */
export async function checkLog({ link, root, opts, words, setStatus }) {
  let expect;
  try {
    expect = parseExpect(opts['expect-log']);
  } catch (e) {
    console.error(`wb: ${errorText(e)}`);
    process.exit(2);
  }
  const runDir = opts.emu ? path.resolve(root, opts['run-dir'] ?? 'out/native/run') : undefined;
  const dir = path.join(root, 'out/runs/device-log', slug(opts.emu ? `emu-${path.basename(runDir)}` : opts.port));
  const check = new LogCheck({
    source: link.session,
    memory: fileLogMemory(runDir ? path.join(runDir, 'log-position.json') : path.join(dir, 'position.json')),
    clock: opts.emu ? link.session.clock : wallClock,
    expect,
  });
  let begun = false;
  try {
    await check.begin();
    begun = true;
  } catch (e) {
    console.error(`wb: log: could not take the position of the log: ${errorText(e)}`);
  }
  const close = link.close.bind(link);
  link.close = async () => {
    link.close = close;
    if (begun)
      try {
        const report = await check.end();
        const file = saveFullLog(report, path.join(dir, `${stamp()}-${words.slice(0, 2).join('-')}.log`));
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
        console.error(`wb: log: could not read the log: ${errorText(e)}`);
      }
    await close();
  };
}
