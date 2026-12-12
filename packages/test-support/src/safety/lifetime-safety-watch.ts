import { type Device, type Session } from '../index.ts';
import { record } from '../rig/artifacts.ts';
import { bounded } from '../guest/guest-access.ts';
import { RuntimeClaims } from './runtime-claims.ts';
import type { RuntimePlan } from '../rig/runtime-plan.ts';
import { runtimeSafety, type SafetyPolicy } from './write-safety.ts';
import type { SafetyReport } from '../rig/rig-options.ts';

export interface LifetimeSafetyInit {
  device: Device;
  /** The base path of the sequenced watch logs (`runtimeWatchEnv`). */
  watchOutput: string;
  /** The artifact directory the report is recorded in. */
  artifacts: string;
  policy: SafetyPolicy;
  storeExtra?: Iterable<number>;
  /** Replaces the span store, for a test. A watch always has one: there is no way to build it without. */
  claims?: RuntimeClaims;
  /** State shared across the watches of one fixture's daemons (a restart after a failed case makes a new watch). */
  overlays?: string[];
  /** Replaces the safety check, for a test. */
  check?: typeof runtimeSafety;
}

/**
 * The write watch of one daemon lifetime: its log, the exported overlays, the write-watch sequence numbers of the emulators seen, the services on the cards and the runtime's own
 * claimed spans. A heap device claims its spans after the watch is armed, so the watch's own `ALLOW_PC` cannot name them: they come from each boot's
 * `DKRT_MEM`, noted at every case end, and every check discounts them. The claims belong to the watch (no way to check without them).
 */
export class LifetimeSafetyWatch {
  readonly #init: LifetimeSafetyInit;
  readonly #claims: RuntimeClaims;
  readonly #overlays: string[];
  /** `watch_seq` of the emulators seen: one per emulator object (a snapshot restore into one keeps it, a new one takes the next). */
  readonly #emulators: Set<number>;
  readonly #services = new Set<string>();
  readonly #extra: Set<number>;

  constructor(init: LifetimeSafetyInit) {
    this.#init = init;
    this.#claims = init.claims ?? new RuntimeClaims();
    this.#overlays = init.overlays ?? [];
    this.#emulators = new Set();
    this.#extra = new Set(init.storeExtra ?? []);
  }

  /** The exported overlay of every finished case (the suite's evidence appends to it). */
  get overlays(): string[] {
    return this.#overlays;
  }

  /** The emulator a runtime status shows (its `watch_seq`). The log of every emulator seen must exist after close, and those below it. */
  rememberEmulator(status: { watch_seq?: unknown }): void {
    // null: the daemon has no emulator yet (it spawned without firmware), so this case has no log to expect
    if (status.watch_seq === null) return;
    if (typeof status.watch_seq !== 'number')
      throw new Error('runtime status has no watch_seq: the daemon binary is too old, rebuild it');
    this.#emulators.add(status.watch_seq);
  }

  /** The least number of logs the check needs: one past the highest emulator seen, and at least one. */
  get emulatorsExpected(): number {
    return Math.max(1, ...[...this.#emulators].map((n) => n + 1));
  }

  addOverlay(file: string): void {
    this.#overlays.push(file);
  }

  addCardServices(names: Iterable<string>): void {
    for (const name of names) this.#services.add(name);
  }

  /** Store sectors that the scenario writes on purpose. */
  allowStoreWrites(sectors: Iterable<number>): void {
    for (const sector of sectors) this.#extra.add(sector);
  }

  /** At a case end, before the session's state is discarded: the emulator of this boot and its claimed spans. */
  async endCase(session: Session, plan: RuntimePlan): Promise<void> {
    this.rememberEmulator(await bounded(() => session.status()));
    await this.#claims.note(session, plan);
  }

  /** After the owned emulators exited: the safety check over every log and overlay, with the claimed spans. The report is recorded in the artifacts. */
  afterClose(): SafetyReport {
    const { device, watchOutput, artifacts, policy, check = runtimeSafety } = this.#init;
    const report = check(
      device,
      watchOutput,
      [...this.#overlays],
      this.emulatorsExpected,
      policy,
      [...this.#extra],
      [...this.#services],
      this.#claims.all(),
    );
    record(artifacts, 'lifetime-safety', report);
    return report;
  }
}
