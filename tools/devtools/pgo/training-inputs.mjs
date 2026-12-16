// What a training reads that the profile key does not hold, and whether a stored training is still current for it.
// The key covers sources, workspace, generated core, rustc, triple, features and the workload NAME. The record also keeps digests of the scenario
// files, the ready inputs and card, the region lists and the workload lists (`inputs`), the desktop crate (dn2) and the replay fixtures (both);
// a training is skipped only when all of them are unchanged. A workload edit none of them sees needs `--force`.
import { pythonJson, sha256Text } from './python-json.mjs';

/** @returns {string} the digest of a JSON value, as the records of earlier trainings took it (Python `json.dumps(sort_keys=True)`) */
export const textDigest = (value) => sha256Text(pythonJson(value, { sortKeys: true }));

/** @returns {object | null} the part of the fixture records that says what the runs replay (not where the fixture lies: a lane has its own copy) */
export const fixtureContent = (records) =>
  records
    ? Object.fromEntries(
        Object.entries(records).map(([name, r]) => [
          name,
          { sha256: r?.sha256 ?? null, firmware_version: r?.firmware_version ?? null },
        ]),
      )
    : null;

const same = (a, b) => textDigest(a) === textDigest(b);

/**
 * Whether the stored training of a key is current: its profile file exists and nothing the key leaves out differs.
 * @param {object | undefined} record the by-key record of the key
 * @param {{ profileExists: boolean, inputs: object, desktop?: string, fixtures?: object }} now `desktop`: the desktop digest (dn2), `fixtures`: the replay records (both)
 */
export const isCurrentTraining = (record, { profileExists, inputs, desktop, fixtures }) => {
  if (!record || !profileExists) return false;
  if (!same(record.inputs ?? null, inputs)) return false;
  if (desktop !== undefined && record.desktop_sha256 !== desktop) return false;
  if (fixtures !== undefined && !same(fixtureContent(record.fixtures), fixtureContent(fixtures))) return false;
  return true;
};

export class TrainingInputs {
  #digests;
  #root;

  /** @param {{ digests: Pick<import('./tree-digest.mjs').TreeDigest, 'file' | 'save'>, root: string }} options */
  constructor({ digests, root }) {
    this.#digests = digests;
    this.#root = root;
  }

  /**
   * The `inputs` a training of `plan` records.
   * @param {{ inputs: { scenarios: string[], ready: Record<string, string>, regions: unknown, workload: unknown } }} plan
   */
  digest(plan, runs) {
    const { scenarios, ready, regions, workload } = plan.inputs;
    const byName = (entries) => Object.fromEntries([...entries].toSorted(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
    const found = {
      scenarios: byName(scenarios.map((file) => [file, this.#digests.file(`${this.#root}/${file}`)])),
      ready: byName(Object.entries(ready).map(([name, path]) => [name, this.#digests.file(path)])),
      regions: textDigest(regions),
      runs,
      workload: textDigest(workload),
    };
    this.#digests.save();
    return found;
  }
}
