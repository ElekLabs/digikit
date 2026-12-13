// Which profile a build of a training target uses, and how well it fits this tree. One policy for every consumer (launchers, the workbench launch,
// `verify_build`, the daemon key, the gate's test builds):
//   key match                      -> ok: the profile, silently
//   key drifted                    -> stale: the newest stored profile of the device, with ONE warning line naming what changed and how to retrain
//                                     (LLVM drops the data of functions whose code changed, so a slightly stale profile is safe)
//   no profile at all              -> error naming the retrain command and the opt-out
//   DIGI_EMU_PGO=0                 -> off: plain build
//   a host or target without PGO   -> off: plain build, never an error (macOS arm64 only; Syntakt has no profile)
//   RUSTFLAGS already set          -> skipped: plain build with a warning
//   no generated core / lock stale -> an error with its own fix
import { realpathSync, statSync } from 'node:fs';
import { basename } from 'node:path';
import { BOTH, NoCore, TARGETS, TOOLCHAIN, bothGenerated, deviceGenerated, supportedHost, toolchainDir } from './env.mjs';
import { FLAGS_TEMPLATE, desktopDigest, hasPgo, hashCache, keyComponents, keyOf } from './key.mjs';
import { newestRecord, profdataPath, readByKey } from './store.mjs';

export const RETRAIN =
  '`mise run perf:pgo` (dn2, dt2 and both), `mise run perf:pgo:dn2`, `mise run perf:pgo:dt2` or `mise run perf:pgo:both` (the two-core desktop build)';

export const missingMessage = (detail, device) =>
  `native PGO: no profile for ${device} (${detail}). Train one with ${RETRAIN}, or set DIGI_EMU_PGO=0 to build without PGO`;

export const staleNotice = (detail, device) =>
  `WARNING: native PGO: the ${device} profile is stale (${detail}); using the newest stored profile (slightly less tuned). Retrain with ${RETRAIN}`;

export const fallbackNotice = (status, detail) =>
  `WARNING: native PGO: ${status} (${detail}); building without PGO (about 30% slower DSP)`;

/** The flag text of a profile-use build. Not part of the key: it only silences partial-mismatch warnings. The path is the real content-named file
 * (never the `current.profdata` link) so every worktree gives the same text for the build cache; a cache key passes a stand-in with `resolve: false`. */
export const useFlags = (profdata, { resolve = true } = {}) =>
  `${FLAGS_TEMPLATE.replace('{profdata}', resolve ? realpathSync(profdata) : profdata)} -Cllvm-args=-no-pgo-warn-mismatch`;

/** The profile the key of this tree selects: `{status: ok|stale|missing, detail, record, profile, desktopChanged}`.
 * ok: a by-key record of this tree's key (detail: its profile file), or the newest record when no key component differs from it. stale: detail names
 * the components that differ; the newest record is used. missing: no record, or its file is gone. */
export const check = (device, { gen, gen2, env = process.env } = {}) => {
  const record = newestRecord(device, env);
  if (!record) return { status: 'missing', detail: 'no manifest' };
  const profdata = profdataPath(record, device, env);
  if (!isFile(profdata)) return { status: 'missing', detail: `profile file ${profdata} is gone` };
  if (!isDir(toolchainDir(env))) return { status: 'stale', detail: `rustup toolchain ${TOOLCHAIN} is not installed`, record, profile: profdata };
  let [gen1, second] = [gen, gen2];
  if (device === BOTH) {
    const [d1, d2] = bothGenerated(env);
    [gen1, second] = [gen || d1, gen2 || d2];
  }
  gen1 ||= deviceGenerated(device, env);
  const hasher = hashCache(device);
  const [components] = keyComponents(device, gen1, hasher, second);
  const desktop = desktopDigest(hasher);
  hasher.save();
  const exact = readByKey(device, keyOf(components), env);
  if (exact && isFile(profdataPath(exact, device, env)))
    return { status: 'ok', detail: profdataPath(exact, device, env), record: exact, profile: profdataPath(exact, device, env), desktopChanged: exact.desktop_sha256 !== desktop };
  const changed = Object.entries(components).filter(([name, value]) => record.components?.[name] !== value).map(([name]) => name);
  if (changed.length) return { status: 'stale', detail: `changed: ${changed.join(', ')}`, record, profile: profdata };
  return { status: 'ok', detail: profdata, record, profile: profdata, desktopChanged: record.desktop_sha256 !== desktop };
};

const isFile = (path) => {
  try {
    return statSync(path).isFile();
  } catch {
    return false;
  }
};
const isDir = (path) => {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
};

/**
 * The decision for one build. `facts`: `optOut` (DIGI_EMU_PGO=0), `host` (a PGO host), `pgo` (the target has a profile), `rustflags` (RUSTFLAGS set),
 * `core` (an error text when the generated core is unknown, else ''), `explicitCore` (the caller names the core: no RUSTFLAGS and core checks, as a
 * test build does), `found` (`check`'s answer, called only when needed).
 * Returns `{state, detail, profile, warning, error, info}`: state is off, skipped, no-core, missing, ok or stale; `error` is the text of a failure the
 * caller may refuse with; `warning` is the one line to print; `info` names the profile in use.
 */
export const decide = (device, facts) => {
  const out = (state, extra = {}) => ({ state, detail: '', profile: '', warning: '', error: '', info: '', ...extra });
  if (facts.optOut) return out('off', { detail: 'DIGI_EMU_PGO=0' });
  if (!facts.host) return out('off', { detail: 'no PGO on this host (macOS arm64 only)' });
  if (!facts.pgo) return out('off', { detail: `no PGO for target ${device}` });
  if (!facts.explicitCore) {
    if (facts.rustflags)
      return out('skipped', { detail: 'RUSTFLAGS is set', warning: fallbackNotice('skipped', 'RUSTFLAGS is set') });
    if (facts.core) return out('no-core', { detail: facts.core, error: facts.core });
  }
  const found = facts.found();
  if (found.status === 'missing' || !found.profile)
    return out('missing', { detail: found.detail, error: missingMessage(found.detail, device) });
  const label = device === 'dn2' ? '' : `${device.toUpperCase()} `;
  if (found.status === 'ok')
    return out('ok', { detail: found.detail, profile: found.profile, info: `native PGO: using ${label}profile ${basename(found.profile)}` });
  return out('stale', { detail: found.detail, profile: found.profile, warning: staleNotice(found.detail, device) });
};

/** `decide` for `device` in this tree. `gen` (and `gen2`) name the core(s) the key is computed with; without them the launcher's own resolution
 * applies and its failures are the states no-core and skipped. */
export const resolveProfile = (device, { env = process.env, gen, gen2 } = {}) => {
  if (!TARGETS.includes(device) && hasPgo(device)) throw new Error(`pgo: unknown target ${device}`);
  const facts = {
    optOut: env.DIGI_EMU_PGO === '0',
    host: supportedHost(),
    pgo: hasPgo(device),
    rustflags: Boolean(env.RUSTFLAGS || env.CARGO_ENCODED_RUSTFLAGS),
    explicitCore: Boolean(gen),
    core: '',
    found: () => check(device, { env, gen, gen2 }),
  };
  if (!facts.explicitCore && facts.pgo && facts.host && !facts.optOut) {
    try {
      deviceGenerated(device, env);
    } catch (err) {
      if (!(err instanceof NoCore)) throw err;
      facts.core = err.message;
    }
  }
  const decision = decide(device, facts);
  return { device, ...decision, flags: decision.profile ? useFlags(decision.profile) : '' };
};
