// `wb pgo`: the PGO profile of the emulator builds. The key, the store of trained profiles and the policy that picks a profile for a build are in
// tools/devtools/pgo/ (one concern per file); this file parses the arguments, calls them and prints.
//
//     wb pgo check   [--device dn2|dt2|both|all]            ok / stale / missing of this tree's key; exit 0 only when every device is ok
//     wb pgo status  [--device ...] [--format json]         per device: the state, the profile in use and when it was trained
//     wb pgo resolve --device D [--gen DIR] [--gen2 DIR] [--format json|flags]
//                                                          the decision for a build: {state, detail, profile, flags, warning, error, info};
//                                                          --gen: a test build of that core (no RUSTFLAGS and core checks);
//                                                          --format flags prints only the RUSTFLAGS text (empty: build plain), warnings and errors on stderr
//     wb pgo key     --device D [--gen DIR] [--gen2 DIR]    {key, components, files, packages, desktop}: what a training records
//     wb pgo record  --device D [--key K]                   {record, profile}: the record of K, else the newest record
//     wb pgo flags   PROFILE [--stand-in]                   the RUSTFLAGS text of a profile-use build (--stand-in: PROFILE is not a file)
//     wb pgo link-current --device D                        point <store>/<D>/<triple>/current.profdata at the newest usable profile
//
// Policy of `resolve` (pgo/profile-resolver.mjs): key match -> ok; drifted key -> the newest stored profile with one warning; no profile -> error
// naming `mise run perf:pgo` and DIGI_EMU_PGO=0; DIGI_EMU_PGO=0, a host that is not macOS arm64 and a target without a profile (Syntakt) -> off (plain).
import { resolve as resolvePath } from 'node:path';
import { fileURLToPath } from 'node:url';
import { NodeFiles } from './pgo/node-files.mjs';
import { Pgo } from './pgo/pgo.mjs';
import { describe } from './pgo/profile-resolver.mjs';
import { useFlags } from './pgo/profile-flags.mjs';
import { TARGETS } from './pgo/targets.mjs';

export const pgoUsage = `wb pgo check [--device dn2|dt2|both|all] | status [--device D] [--format json] | resolve --device D [--gen DIR] [--gen2 DIR] [--format json|flags]
       | key --device D [--gen DIR] [--gen2 DIR] | record --device D [--key K] | flags PROFILE [--stand-in] | link-current --device D`;

const VALUE = new Set(['device', 'gen', 'gen2', 'format', 'key']);
const DEVICES = Object.keys(TARGETS);

const parse = (args) => {
  const opts = {};
  const words = [];
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    if (a.startsWith('--') && VALUE.has(a.slice(2))) {
      if (i + 1 >= args.length) throw new Error(`${a} needs a value`);
      opts[a.slice(2)] = args[++i];
    } else if (a === '--stand-in') opts.standIn = true;
    else if (a.startsWith('--')) throw new Error(`unknown option ${a}\n${pgoUsage}`);
    else words.push(a);
  }
  if (opts.format && !['json', 'text', 'flags'].includes(opts.format))
    throw new Error('--format is json, text or flags');
  return { opts, words };
};

const devices = ({ device = 'all' }) => {
  if (device === 'all') return DEVICES;
  if (!DEVICES.includes(device)) throw new Error(`--device is ${DEVICES.join(', ')} or all (got ${device})`);
  return [device];
};
const target = ({ device }) => {
  if (!DEVICES.includes(device)) throw new Error(`--device is ${DEVICES.join(', ')}`);
  return device;
};
const cores = (opts) => ({ gen: opts.gen && resolvePath(opts.gen), gen2: opts.gen2 && resolvePath(opts.gen2) });

/**
 * Run one `wb pgo` command.
 * @param {string[]} args the words after `pgo`
 * @param {{ env?: Record<string, string | undefined>, out?: Pick<Console, 'log' | 'error'> }} [io]
 * @returns {number} the exit status
 */
export const pgoMain = (args, { env = process.env, out = console } = {}) => {
  const [sub, ...rest] = args;
  const { opts, words } = parse(rest);
  const json = opts.format === 'json';
  if (sub === 'flags') {
    if (words.length !== 1) throw new Error('flags PROFILE');
    out.log(useFlags(words[0], { realpath: (p) => new NodeFiles().realpath(p), standIn: opts.standIn }));
    return 0;
  }
  const pgo = new Pgo({ env });
  const { resolver, store, keys } = pgo;
  if (sub === 'check') {
    const found = devices(opts).map((device) => [device, resolver.check(device, cores(opts))]);
    if (json) {
      const [, first] = found[0];
      out.log(
        JSON.stringify({
          status: first.status,
          detail: first.detail,
          profile: first.profile ?? null,
          desktopChanged: Boolean(first.desktopChanged),
        }),
      );
    } else for (const [device, f] of found) out.log(found.length > 1 ? `${device}: ${describe(f)}` : describe(f));
    return found.every(([, f]) => f.status === 'ok') ? 0 : 1;
  }
  if (sub === 'status') {
    const rows = devices(opts).map((device) => {
      const decision = resolver.resolve(device);
      const record = store.findNewest(device);
      return {
        device,
        state: decision.state,
        detail: decision.detail,
        profile: decision.profile || (record ? store.profilePath(device, record) : ''),
        trained_at: record?.trained_at ?? null,
        store: store.directory(device),
      };
    });
    if (json) out.log(JSON.stringify(rows, null, 2));
    else
      for (const r of rows)
        out.log(
          `${r.device}: ${r.state}${r.detail ? ` ${r.detail}` : ''}${r.trained_at ? ` (trained ${new Date(r.trained_at * 1000).toISOString()})` : ''}`,
        );
    return 0;
  }
  if (sub === 'resolve') {
    const decision = resolver.resolve(target(opts), cores(opts));
    if (json) out.log(JSON.stringify(decision));
    else {
      if (decision.warning) out.error(decision.warning);
      if (decision.error) out.error(decision.error);
      out.log(
        opts.format === 'flags' ? decision.flags : `${decision.state}${decision.detail ? ` ${decision.detail}` : ''}`,
      );
    }
    return decision.error ? 1 : 0;
  }
  if (sub === 'key') {
    const device = target(opts);
    out.log(JSON.stringify({ device, ...keys.compute(device, cores(opts)), desktop: keys.desktopDigest() }));
    return 0;
  }
  if (sub === 'record') {
    const device = target(opts);
    const record = opts.key ? store.findByKey(device, opts.key) : store.findNewest(device);
    out.log(JSON.stringify({ record: record ?? null, profile: record ? store.profilePath(device, record) : null }));
    return 0;
  }
  if (sub === 'link-current') {
    const device = target(opts);
    const linked = store.linkCurrent(device, resolver.usableProfile(device));
    out.log(
      linked ? `native PGO ${device}: ${linked.link} -> ${linked.target}` : `native PGO off for ${device}: no profile`,
    );
    return 0;
  }
  throw new Error(`usage: ${pgoUsage}`);
};

if (process.argv[1] && resolvePath(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    process.exitCode = pgoMain(process.argv.slice(2));
  } catch (error) {
    console.error(`wb pgo: ${error.message}`);
    process.exitCode = 1;
  }
}
