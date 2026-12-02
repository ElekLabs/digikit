// The full-key safety net: the device tests with the FULL daemon key (`DIGI_DAEMON_KEY=full`), so a file wrongly listed as plumbing
// in tools/devtools/emud_key.py shows within a day. It reuses test-subset.mjs (the merge-tier selection plus the smoke set) and the
// Nx launcher; the device targets take their emulator admission through emu-slot.mjs as in any gate. The result is one record in
// `<git common dir>/safety-net.json` (tools/nx/safety-net/record.mjs); `mise run status` and `gate-history.mjs --safety-net` show it.
//   mise run test:safety-net -- [--explain] [--full] [--limit N] [--base REF] [--wait MIN] [--allow-dirty]
// Merge tier (default): the halves the changes since the last full run select (base: its commit, else five merges back), plus the smoke set.
// `--full` (or DIGIKIT_TIER=full): every device half and the full-tier-only halves. `--limit N`: only the first N halves, no smoke
// set (a bounded run; it does not count as a fresh run for staleness). A failed half is re-run with the guest key and the record says
// whether it passes: a half that fails only under the full key points at a misclassified plumbing file.
// A merge-slot holder (`<git common dir>/merge-slot.json`) goes first: the run waits (--wait MIN) or exits 75 without a record.
import { spawnSync } from 'node:child_process';
import { readFileSync, realpathSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { installShutdown, spawnTagged } from './gate.mjs';
import { readMergeSlot } from './status/mergeslot.mjs';
import { describeRun, failedHalves, halvesRun, lastFullRun, makeRun } from './safety-net/record.mjs';
import { commonDir, readRecord, writeRun } from './safety-net/store.mjs';

const git = (...args) => {
  const r = spawnSync('git', args, { encoding: 'utf8' });
  return r.status === 0 ? r.stdout.trim() : undefined;
};
const isAncestor = (a, b) => spawnSync('git', ['merge-base', '--is-ancestor', a, b]).status === 0;

const NX = ['tools/nx/remote-cache.mjs', 'exec', '--access', 'rw', '--', 'pnpm', 'nx:pilot'];

// The commands of a run, each run with the full key. A bounded run is always the subset selection.
export const plan = ({ full, limit, base, explain }) => {
  const subset = ['tools/nx/test-subset.mjs', '--gate', '--base', base, '--wide'];
  if (limit) subset.push('--limit', String(limit));
  if (!explain) subset.push('--run');
  if (!full || limit) return [{ file: 'node', args: subset }];
  // the whole device tier: every half, then the halves that only the full tier runs
  const gate = ['tools/nx/gate.mjs', '--level', 'e2e', '--all', ...(explain ? ['--explain'] : [])];
  const only = ['run-many', '-t', 'test-device-full', '--output-style=static-failures-only'];
  return [
    { file: 'node', args: gate },
    { file: 'node', args: explain ? ['tools/nx/nx.mjs', ...only, '--dry-run'] : [...NX, ...only] },
  ];
};

// The re-run of one half with the guest key: the half id is `project:target`.
export const guestRecheck = (id) => {
  const [project, target] = id.split(':');
  return [...NX, 'run-many', '-t', target, '-p', project, '--output-style=static-failures-only'];
};

const optionOf = (args, name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
const fileIo = {
  read: (f) => {
    try {
      return readFileSync(f, 'utf8');
    } catch {
      return undefined;
    }
  },
};

const main = async () => {
  const args = process.argv.slice(2);
  const explain = args.includes('--explain');
  const full = args.includes('--full') || process.env.DIGIKIT_TIER === 'full';
  const tier = full ? 'full' : 'merge';
  const limit = optionOf(args, '--limit') ? Number(optionOf(args, '--limit')) : undefined;
  if (limit !== undefined && !(Number.isInteger(limit) && limit > 0)) {
    console.error('safety-net: --limit needs a positive number of halves');
    process.exit(2);
  }
  const dir = commonDir();
  const last = lastFullRun(readRecord(dir));
  const head = git('rev-parse', 'HEAD');
  const base =
    optionOf(args, '--base') ??
    (last && last.commit !== head && isAncestor(last.commit, 'HEAD')
      ? last.commit
      : (git('rev-parse', 'HEAD~5') ?? 'origin/main'));
  const env = { ...process.env, DIGI_DAEMON_KEY: 'full', ...(full ? { DIGIKIT_TIER: 'full' } : {}) };
  process.env.DIGI_GATE_BASE ||= base;
  const commands = plan({ full, limit, base, explain });
  console.log(
    `safety-net: ${tier} tier, full daemon key (DIGI_DAEMON_KEY=full), base ${base}${limit ? `, limit ${limit}` : ''}`,
  );
  console.log(`safety-net: ${describeRun(last, Date.now())}`);
  if (explain) {
    for (const c of commands) {
      console.log(`safety-net: ${c.file} ${c.args.join(' ')}`);
      const done = spawnSync(c.file, c.args, { stdio: 'inherit', env });
      if (done.status !== 0) process.exit(done.status ?? 1);
    }
    return;
  }
  if (spawnSync('git', ['diff', '--quiet', 'HEAD']).status !== 0 && !args.includes('--allow-dirty')) {
    console.error('safety-net: uncommitted changes; the record names a commit (--allow-dirty to run anyway)');
    process.exit(2);
  }
  // Yield to the merge-slot holder: emu-slot.mjs also ranks its lane first, but a long run would still hold slots it needs.
  const waitUntil = Date.now() + Number(optionOf(args, '--wait') ?? 0) * 60000;
  for (;;) {
    const slot = readMergeSlot({ io: fileIo, commonDir: dir });
    if (slot.state !== 'held') break;
    if (Date.now() >= waitUntil) {
      console.log(
        `safety-net: the merge slot is held by ${slot.holder}${slot.pr ? ` (PR ${slot.pr})` : ''}; yielding, no run recorded`,
      );
      process.exit(75);
    }
    await new Promise((r) => setTimeout(r, 60000));
  }
  installShutdown();
  const startedAt = Date.now();
  const lines = [];
  let status = 0;
  for (const c of commands) {
    console.log(`safety-net: ${c.file} ${c.args.join(' ')}`);
    status = (await spawnTagged(c.file, c.args, env, 'safety-net', { onLine: (l) => lines.push(l) })) || status;
  }
  const failed = [];
  for (const id of failedHalves(lines)) {
    console.log(`safety-net: re-running ${id} with the guest key`);
    const guestEnv = { ...process.env };
    delete guestEnv.DIGI_DAEMON_KEY;
    const code = await spawnTagged('node', guestRecheck(id), guestEnv, 'guest-key', {});
    failed.push({ id, guestKey: code === 0 ? 'pass' : 'fail' });
  }
  // A failure with no failed-task line (a crash before any task) still fails the run.
  if (status !== 0 && !failed.length) failed.push({ id: 'run', guestKey: 'unchecked' });
  const none = lines.some((l) => /no file changed since|nothing to run/.test(l));
  const run = makeRun({
    at: startedAt,
    commit: head,
    base,
    tier,
    halves: none ? 0 : Math.max(halvesRun(lines), failed.length),
    failed,
    minutes: Math.round((Date.now() - startedAt) / 6000) / 10,
    limit,
    onMain: isAncestor(head, 'origin/main'),
  });
  writeRun(run, dir);
  console.log(`safety-net: ${describeRun(run, Date.now())}`);
  for (const f of failed) console.log(`  failed ${f.id}: guest key ${f.guestKey}`);
  process.exit(failed.length ? 1 : 0);
};

if (process.argv[1] && realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) await main();
