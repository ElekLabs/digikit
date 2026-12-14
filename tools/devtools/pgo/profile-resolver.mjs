// Which profile a build of a training target uses, and how well it fits this tree. One policy for every consumer (the launchers, the workbench launch,
// `verify_build`, the daemon key, the gate's test builds):
//   key match                      -> ok: the profile, silently
//   key drifted                    -> stale: the newest stored profile of the device, with ONE warning line naming what changed and how to retrain
//                                     (LLVM drops the data of functions whose code changed, so a slightly stale profile is safe)
//                                    (the key is computed only when the store has a record: with none the answer is `missing` at once)
//   no profile at all              -> error naming the retrain command and the opt-out
//   DIGI_EMU_PGO=0                 -> off: plain build
//   a host or target without PGO   -> off: plain build, never an error (macOS arm64 only; Syntakt has no profile)
//   RUSTFLAGS already set          -> skipped: plain build with a warning
//   no generated core              -> no-core: an error with its own fix
// The workbench dev launch (`launchDecision`) never blocks: every error of the policy, and a key that cannot be computed, becomes one loud warning
// and a plain build.
import { basename } from 'node:path';
import { MissingCore } from './generated-cores.mjs';
import { useFlags } from './profile-flags.mjs';
import { changedComponents } from './profile-key.mjs';
import { targetOf } from './training-targets.mjs';

export const RETRAIN =
  '`mise run perf:pgo` (dn2, dt2 and both), `mise run perf:pgo:dn2`, `mise run perf:pgo:dt2` or `mise run perf:pgo:both` (the two-core desktop build)';

export const missingMessage = (detail, device) =>
  `native PGO: no profile for ${device} (${detail}). Train one with ${RETRAIN}, or set DIGI_EMU_PGO=0 to build without PGO`;

export const staleNotice = (detail, device) =>
  `WARNING: native PGO: the ${device} profile is stale (${detail}); using the newest stored profile (slightly less tuned). Retrain with ${RETRAIN}`;

export const skippedNotice = (detail) =>
  `WARNING: native PGO: skipped (${detail}); building without PGO (about 30% slower DSP)`;

/** @typedef {{ status: 'ok' | 'stale' | 'missing', detail: string, profile?: string, desktopChanged?: boolean }} Found */
/** @typedef {{ state: string, detail: string, profile: string, warning: string, error: string, info: string }} Decision */

/**
 * The decision for one build from the facts about it.
 *   `optOut` DIGI_EMU_PGO=0; `host` a host with PGO; `pgo` the target has a profile; `rustflags` RUSTFLAGS is set; `core` the error text of a generated core
 *   that is unknown ('' when known); `explicitCore` the caller names the core (a test build): RUSTFLAGS and the core are not asked about;
 *   `found()` the profile of this tree, called only when the decision needs it.
 * `state` is off, skipped, no-core, missing, ok or stale; `error` is a failure the caller may refuse with; `warning` is the one line to print;
 * `info` names the profile in use.
 * @returns {Decision}
 */
export const decide = (device, facts) => {
  const out = (state, extra = {}) => ({ state, detail: '', profile: '', warning: '', error: '', info: '', ...extra });
  if (facts.optOut) return out('off', { detail: 'DIGI_EMU_PGO=0' });
  if (!facts.host) return out('off', { detail: 'no PGO on this host (macOS arm64 only)' });
  if (!facts.pgo) return out('off', { detail: `no PGO for target ${device}` });
  if (!facts.explicitCore) {
    if (facts.rustflags)
      return out('skipped', { detail: 'RUSTFLAGS is set', warning: skippedNotice('RUSTFLAGS is set') });
    if (facts.core) return out('no-core', { detail: facts.core, error: facts.core });
  }
  const found = facts.found();
  if (found.status === 'missing' || !found.profile)
    return out('missing', { detail: found.detail, error: missingMessage(found.detail, device) });
  if (found.status === 'ok') {
    const label = targetOf(device).label;
    return out('ok', {
      detail: found.detail,
      profile: found.profile,
      info: `native PGO: using ${label}profile ${basename(found.profile)}`,
    });
  }
  return out('stale', { detail: found.detail, profile: found.profile, warning: staleNotice(found.detail, device) });
};

/**
 * The decision of the workbench dev launch from the decision of the build policy: an error (no profile, no generated core, a key that cannot be
 * computed) turns into ONE warning naming it and its fix, and a plain build. A usable profile (ok, stale) and the opt-outs pass unchanged.
 * @param {Decision} decision
 * @returns {Decision}
 */
export const launchDecision = (decision) =>
  decision.error
    ? {
        ...decision,
        state: 'off',
        profile: '',
        error: '',
        info: '',
        warning: `WARNING: ${decision.error}; building without PGO (about 30% slower DSP)`,
      }
    : decision;

/** @returns {Decision} what the policy says when the key of `device` cannot be computed (a stale Cargo.lock, a vanished tree) */
export const failedDecision = (device, error) => ({
  state: 'error',
  detail: error.message,
  profile: '',
  warning: '',
  error: `native PGO: cannot decide the ${device} profile (${error.message})`,
  info: '',
});

/** @returns {string} the one line `wb pgo check` prints for a profile of this tree */
export const describe = (found) => {
  if (found.status === 'ok' && found.desktopChanged) return 'ok (desktop crate changed; profile reused)';
  return found.status === 'missing' ? `missing (${found.detail})` : `${found.status} ${found.detail}`;
};

export class ProfileResolver {
  #store;
  #keys;
  #cores;
  #toolchain;
  #files;
  #env;

  /**
   * @param {{ store: import('./profile-store.mjs').ProfileStore, keys: import('./profile-key.mjs').ProfileKey,
   *   cores: import('./generated-cores.mjs').GeneratedCores, toolchain: import('./toolchain.mjs').Toolchain,
   *   files: import('./node-file-system.mjs').NodeFileSystem, env: Record<string, string | undefined> }} options
   */
  constructor({ store, keys, cores, toolchain, files, env }) {
    this.#store = store;
    this.#keys = keys;
    this.#cores = cores;
    this.#toolchain = toolchain;
    this.#files = files;
    this.#env = env;
  }

  /**
   * The profile this tree's key selects for `device`: ok (a record of this key, or the newest record when no key component differs from it), stale
   * (the newest record; `detail` names the components that differ) or missing (no record, or its file is gone). `gen` and `gen2` name the core(s) the
   * key is computed with; without them the target's own resolution applies.
   * @returns {Found}
   * @throws {MissingCore} when the generated core of the target is unknown
   */
  check(device, { gen, gen2 } = {}) {
    if (!this.#store.hasRecords(device)) return { status: 'missing', detail: 'no manifest' };
    const record = this.#store.findNewest(device);
    const profile = record && this.#store.profilePath(device, record);
    if (profile && !this.#files.isFile(profile))
      return { status: 'missing', detail: `profile file ${profile} is gone` };
    if (!this.#toolchain.installed()) {
      return profile
        ? { status: 'stale', detail: `rustup toolchain ${this.#toolchain.name} is not installed`, profile }
        : { status: 'missing', detail: 'no manifest' };
    }
    const { components, key } = this.#keys.compute(device, { gen, gen2 });
    const desktop = this.#keys.desktopDigest();
    const exact = this.#store.findByKey(device, key);
    const exactProfile = exact?.profdata && this.#store.profilePath(device, exact);
    if (exactProfile && this.#files.isFile(exactProfile))
      return {
        status: 'ok',
        detail: exactProfile,
        profile: exactProfile,
        desktopChanged: exact.desktop_sha256 !== desktop,
      };
    if (!record) return { status: 'missing', detail: 'no manifest' };
    const changed = changedComponents(components, record.components);
    if (changed.length) return { status: 'stale', detail: `changed: ${changed.join(', ')}`, profile };
    return { status: 'ok', detail: profile, profile, desktopChanged: record.desktop_sha256 !== desktop };
  }

  /**
   * The decision for a build of `device` (see `decide`) with the flag text of its profile.
   * @returns {Decision & { device: string, flags: string }}
   */
  resolve(device, { gen, gen2 } = {}) {
    const facts = {
      optOut: this.#env.DIGI_EMU_PGO === '0',
      host: this.#toolchain.supportsPgo,
      pgo: this.#keys.has(device),
      rustflags: Boolean(this.#env.RUSTFLAGS || this.#env.CARGO_ENCODED_RUSTFLAGS),
      explicitCore: Boolean(gen),
      core: '',
      found: () => this.check(device, { gen, gen2 }),
    };
    if (!facts.explicitCore && facts.pgo) {
      try {
        this.#cores.forDevice(device);
      } catch (error) {
        if (!(error instanceof MissingCore)) throw error;
        facts.core = error.message;
      }
    }
    const decision = decide(device, facts);
    const realpath = (path) => this.#files.realpath(path);
    return { device, ...decision, flags: decision.profile ? useFlags(decision.profile, { realpath }) : '' };
  }

  /**
   * The decision for the workbench dev launch of `device`: `resolve` through `launchDecision`, so nothing blocks it.
   * @returns {Decision & { device: string, flags: string }}
   */
  resolveForLaunch(device) {
    let decision;
    try {
      decision = this.resolve(device);
    } catch (error) {
      decision = { device, flags: '', ...failedDecision(device, error) };
    }
    const launch = launchDecision(decision);
    return { ...launch, flags: launch.profile ? launch.flags : '' };
  }
}
