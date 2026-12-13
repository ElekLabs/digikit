// `wb pgo`: the PGO profile of the emulator builds. One owner of the profile key, the store of trained profiles and the policy that picks
// a profile for a build (tools/devtools/pgo/). The launchers, the workbench launch and the daemon key ask here.
//
//     wb pgo check   [--device dn2|dt2|both|all]            ok / stale / missing of this tree's key; exit 0 only when every device is ok
//     wb pgo status  [--device ...] [--format json]         per device: the state, the profile in use and when it was trained
//     wb pgo resolve --device D [--gen DIR] [--gen2 DIR] [--format json]
//                                                          the decision for a build: {state, detail, profile, flags, warning, error, info}
//                                                          (--gen: a test build of that core: no RUSTFLAGS and core checks)
//     wb pgo key     --device D [--gen DIR] [--gen2 DIR]    {key, components, files, packages, desktop}: what a training records
//     wb pgo record  --device D [--key K]                   {record, profile}: the by-key record of K, else the newest record
//     wb pgo flags   PROFILE [--stand-in]                   the RUSTFLAGS text of a profile-use build (--stand-in: PROFILE is not resolved)
//     wb pgo link-current --device D                        point <store>/<D>/<triple>/current.profdata at the newest usable profile
//
// Policy of `resolve` (pgo/resolve.mjs): key match -> ok; drifted key -> the newest stored profile with one warning; no profile -> error
// naming `mise run perf:pgo` and DIGI_EMU_PGO=0; DIGI_EMU_PGO=0, a host that is not macOS arm64 and a target without a profile (Syntakt) -> off (plain).
import { fileURLToPath } from 'node:url';
import { resolve as resolvePath } from 'node:path';
import { TARGETS } from './pgo/env.mjs';
import { desktopDigest, graphPackages, hashCache, keyComponents, keyOf } from './pgo/key.mjs';
import { check, resolveProfile, useFlags } from './pgo/resolve.mjs';
import { bothGenerated, deviceGenerated } from './pgo/env.mjs';
import { linkCurrent, newestRecord, profdataPath, readByKey, storeDir } from './pgo/store.mjs';

export const pgoUsage = `wb pgo check [--device dn2|dt2|both|all] | status [--device D] [--format json] | resolve --device D [--gen DIR] [--gen2 DIR] [--format json]
       | key --device D [--gen DIR] [--gen2 DIR] | record --device D [--key K] | flags PROFILE [--stand-in] | link-current --device D`;

const VALUE = new Set(['device', 'gen', 'gen2', 'format', 'key']);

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
  return { opts, words };
};

const devices = (opts) => {
  const device = opts.device ?? 'all';
  if (device === 'all') return TARGETS;
  if (!TARGETS.includes(device)) throw new Error(`--device is ${TARGETS.join(', ')} or all (got ${device})`);
  return [device];
};
const one = (opts) => {
  if (!opts.device || !TARGETS.includes(opts.device)) throw new Error(`--device is ${TARGETS.join(', ')}`);
  return opts.device;
};
const gens = (opts, env) => ({ gen: opts.gen && resolvePath(opts.gen), gen2: opts.gen2 && resolvePath(opts.gen2), env });

const line = (found) => {
  if (found.status === 'ok' && found.desktopChanged) return 'ok (desktop crate changed; profile reused)';
  return found.status === 'missing' ? `missing (${found.detail})` : `${found.status} ${found.detail}`;
};

/** The profile a build uses, whatever its state (ok or stale), else undefined. */
export const newestProfile = (device, env = process.env) => {
  const r = resolveProfile(device, { env });
  return r.state === 'ok' || r.state === 'stale' ? r.profile : undefined;
};

/** Run one `wb pgo` command; returns the exit status. */
export const pgoMain = (args, env = process.env, out = console) => {
  const [sub, ...rest] = args;
  const { opts, words } = parse(rest);
  const json = opts.format === 'json';
  if (opts.format && !['json', 'text'].includes(opts.format)) throw new Error('--format is json or text');
  if (sub === 'check') {
    let status = 0;
    for (const device of devices(opts)) {
      const found = check(device, { env });
      out.log(devices(opts).length > 1 ? `${device}: ${line(found)}` : line(found));
      if (found.status !== 'ok') status = 1;
    }
    return status;
  }
  if (sub === 'status') {
    const rows = devices(opts).map((device) => {
      const record = newestRecord(device, env);
      const r = resolveProfile(device, { env });
      return {
        device,
        state: r.state,
        detail: r.detail,
        profile: r.profile || (record ? profdataPath(record, device, env) : ''),
        trained_at: record?.trained_at ?? null,
        store: storeDir(device, env),
      };
    });
    if (json) out.log(JSON.stringify(rows, null, 2));
    else for (const r of rows) out.log(`${r.device}: ${r.state}${r.detail ? ` ${r.detail}` : ''}${r.trained_at ? ` (trained ${new Date(r.trained_at * 1000).toISOString()})` : ''}`);
    return 0;
  }
  if (sub === 'resolve') {
    const r = resolveProfile(one(opts), gens(opts, env));
    if (json) out.log(JSON.stringify(r));
    else {
      out.log(`${r.state}${r.detail ? ` ${r.detail}` : ''}`);
      if (r.warning) out.error(r.warning);
      if (r.error) out.error(r.error);
    }
    return r.error ? 1 : 0;
  }
  if (sub === 'key') {
    const device = one(opts);
    const g = gens(opts, env);
    let gen = g.gen;
    let gen2 = g.gen2;
    if (device === 'both') [gen, gen2] = [gen ?? bothGenerated(env)[0], gen2 ?? bothGenerated(env)[1]];
    gen ??= deviceGenerated(device, env);
    const hasher = hashCache(device);
    const [components, files] = keyComponents(device, gen, hasher, gen2);
    const desktop = desktopDigest(hasher);
    hasher.save();
    out.log(JSON.stringify({ device, key: keyOf(components), components, files, packages: graphPackages(device), desktop }));
    return 0;
  }
  if (sub === 'record') {
    const device = one(opts);
    const record = opts.key ? readByKey(device, opts.key, env) : newestRecord(device, env);
    out.log(JSON.stringify({ record: record ?? null, profile: record ? profdataPath(record, device, env) : null }));
    return 0;
  }
  if (sub === 'flags') {
    if (words.length !== 1) throw new Error('flags PROFILE');
    out.log(useFlags(words[0], { resolve: !opts.standIn }));
    return 0;
  }
  if (sub === 'link-current') {
    const device = one(opts);
    const linked = linkCurrent(device, newestProfile(device, env), env);
    out.log(linked ? `native PGO ${device}: ${linked.link} -> ${linked.target}` : `native PGO off for ${device}: no profile`);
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
