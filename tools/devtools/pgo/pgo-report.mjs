// What `wb pgo` prints for its read-only commands and with which exit status: one object, so the CLI only parses, calls and prints.
import { useFlags } from './profile-flags.mjs';
import { describe } from './profile-resolver.mjs';

/** @typedef {{ out: string[], err: string[], status: number }} Report  lines for stdout and stderr, and the exit status */

const report = (out, status = 0, err = []) => ({ out, err, status });

export class PgoReport {
  #resolver;
  #store;
  #keys;
  #cores;
  #realpath;

  /** @param {{ resolver: import('./profile-resolver.mjs').ProfileResolver, store: import('./profile-store.mjs').ProfileStore, keys: import('./profile-key.mjs').ProfileKey, cores: import('./generated-cores.mjs').GeneratedCores, realpath: (path: string) => string }} options */
  constructor({ resolver, store, keys, cores, realpath }) {
    this.#resolver = resolver;
    this.#store = store;
    this.#keys = keys;
    this.#cores = cores;
    this.#realpath = realpath;
  }

  /** `check`: the state of the profile of each device for this tree's key; status 0 only when every device is ok. JSON: an object for one device, a list for several. */
  check(devices, { cores = {}, json = false } = {}) {
    const found = devices.map((device) => ({ device, ...this.#resolver.check(device, cores) }));
    const status = found.every((f) => f.status === 'ok') ? 0 : 1;
    if (json) {
      const rows = found.map((f) => ({
        ...(devices.length > 1 ? { device: f.device } : {}),
        status: f.status,
        detail: f.detail,
        profile: f.profile ?? null,
        desktopChanged: Boolean(f.desktopChanged),
      }));
      return report([JSON.stringify(devices.length > 1 ? rows : rows[0])], status);
    }
    return report(
      found.map((f) => (devices.length > 1 ? `${f.device}: ${describe(f)}` : describe(f))),
      status,
    );
  }

  /** `status`: per device the decision, the profile in use and when it was trained (always status 0). */
  status(devices, { json = false } = {}) {
    const rows = devices.map((device) => {
      const decision = this.#resolver.resolve(device);
      const record = this.#store.findNewest(device);
      return {
        device,
        state: decision.state,
        detail: decision.detail,
        profile: decision.profile || (record ? this.#store.profilePath(device, record) : ''),
        trained_at: record?.trained_at ?? null,
        store: this.#store.directory(device),
      };
    });
    if (json) return report([JSON.stringify(rows, null, 2)]);
    return report(
      rows.map(
        (r) =>
          `${r.device}: ${r.state}${r.detail ? ` ${r.detail}` : ''}${r.trained_at ? ` (trained ${new Date(r.trained_at * 1000).toISOString()})` : ''}`,
      ),
    );
  }

  /** `resolve`: the decision for a build; status 1 when the policy refuses it (`launch`: never). Format json, flags or text. */
  resolve(device, { cores = {}, format = 'text', launch = false } = {}) {
    const decision = launch ? this.#resolver.resolveForLaunch(device) : this.#resolver.resolve(device, cores);
    const err = [decision.warning, decision.error].filter(Boolean);
    const status = decision.error ? 1 : 0;
    if (format === 'json') return report([JSON.stringify(decision)], status);
    const text =
      format === 'flags' ? decision.flags : `${decision.state}${decision.detail ? ` ${decision.detail}` : ''}`;
    return report([text], status, err);
  }

  /** `resolve --launch` when the resolution itself failed (not a git checkout, ...): one warning and a plain build, never a failure. */
  static launchFailed(error, { format = 'text' } = {}) {
    const warning = `WARNING: native PGO: ${String(error.message || error).split('\n')[0]}; building without PGO (about 30% slower DSP)`;
    const text = format === 'json' ? JSON.stringify({ state: 'off', profile: '', flags: '', warning }) : '';
    return report([text], 0, [warning]);
  }

  /** `flags`: the RUSTFLAGS text of a build that uses `profile` (`standIn`: it names no file). */
  flags(profile, { standIn = false } = {}) {
    return report([useFlags(profile, { realpath: this.#realpath, standIn })]);
  }

  /** `cores`: the generated core(s) a profile of `device` is keyed with, `{ gen, gen2 }` (`gen2` only for `both`); a missing core is an error with its fix. */
  cores(device) {
    return report([JSON.stringify(this.#cores.select(device))]);
  }

  /** `key`: what a training of `device` records. */
  key(device, { cores = {} } = {}) {
    return report([
      JSON.stringify({ device, ...this.#keys.compute(device, cores), desktop: this.#keys.desktopDigest() }),
    ]);
  }

  /** `record`: the store record of `key`, else the newest record, and its profile. */
  record(device, key) {
    const record = key ? this.#store.findByKey(device, key) : this.#store.findNewest(device);
    return report([
      JSON.stringify({ record: record ?? null, profile: record ? this.#store.profilePath(device, record) : null }),
    ]);
  }

  /** `link-current`: point the shared link at the newest stored profile. */
  linkCurrent(device) {
    const linked = this.#store.linkNewest(device);
    return report([
      linked ? `native PGO ${device}: ${linked.link} -> ${linked.target}` : `native PGO off for ${device}: no profile`,
    ]);
  }
}
