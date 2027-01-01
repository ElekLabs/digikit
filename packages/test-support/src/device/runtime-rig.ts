import fs from 'node:fs';
import { randomUUID } from 'node:crypto';
import os from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, expect } from 'vitest';
import type { EmuRpcCall } from '@digi/dk-session';
import { supervisor } from '@digi/control-client';
import { button } from '../keys.ts';
import type { Device } from '../firmware-inputs.ts';
import { Session, type RuntimeBaseline } from './session.ts';
import { aggregate } from '../rig/aggregate-error.ts';
import { fileTemp } from '../rig/file-temp.ts';
import type { RuntimeCase, TestRuntime } from './test-runtime.ts';
import { setTimingContext, timePhase } from '../emulator/timing.ts';
import { withWaitApi } from '../rig/wait-api.ts';
import { startNoProgressWatchdog, type Watchdog } from '../emulator/watchdog.ts';
import { record } from '../rig/artifacts.ts';
import { claimRunDir, FIRMWARE, options } from '../emulator/devices.ts';
import type { RunDirClaim } from '../emulator/run-claim.ts';
import { RuntimeClaims } from '../safety/runtime-claims.ts';
import {
  planSymbol,
  prepareOfflineWith,
  prepareRuntimePlanListedOffline,
  prepareRuntimePlanOldestCore,
  prepareRuntimePlanOffline,
  type PreparedRuntimePlan,
} from '../rig/runtime-plan.ts';
import { emulatorDk } from '../rig/waits.ts';
import { LIVE_STABLE_BLOCKS } from '../card/live-card.ts';
import { runtimeWatchEnv } from '../safety/write-safety.ts';
import { bootIdentityGuard } from '../rig/boot-guard.ts';
import type { ResolvedImage } from '../rig/image.ts';
import { LifetimeSafetyWatch } from '../safety/lifetime-safety-watch.ts';
import { liveSessionFiles } from './live-session.ts';
import { presetBaselines } from '../rig/preset-cards.ts';
import { isSetupOnlyStop, setupOnly, SetupOnlyStop } from '../rig/setup-only.ts';
import { skipWhenStopped } from '../rig/setup-only-skip.ts';
import { keptTestRefusal } from '../dev/kept-test.ts';
import { DaemonOwner } from './daemon-owner.ts';
import { reusableLifecycle } from './reusable-lifecycle.ts';
import { resolveRigOptions, type ResolvedRigOptions } from '../rig/rig-defaults.ts';
import type { RigOptions } from '../rig/rig-options.ts';

/** What a started rig holds. */
export interface RigStart {
  readonly session: Session;
  readonly artifacts: string;
  /** Undefined for a `daemon` image: the daemon patches stock itself, there is no plan. */
  readonly prepared: PreparedRuntimePlan | undefined;
  /** Undefined without a runtime image or with `safety.policy: 'off'`. */
  readonly watch: LifetimeSafetyWatch | undefined;
  /** The timing context of the daemon (scope, device and a session id). */
  readonly context: { scope: string; device: Device; session: string };
}

/** The effects of the start sequence, so the sequence itself runs against fakes. */
export interface RigSteps {
  /** `DIGI_REPLAY` names a trace. */
  replayRequested(): boolean;
  /** Setup-only audit (`DIGI_READ_AUDIT_SETUP_ONLY`): the start stops after `prepareCards`, before the daemon. */
  setupOnly(): boolean;
  /** Builds or fetches the cards a daemon start would read (setup-only mode runs it in place of the start). */
  prepareCards(): Promise<void>;
  claimRunDir(): RunDirClaim | undefined;
  makeArtifacts(scope: string): string;
  prepareImage(image: ResolvedImage, artifacts: string): Promise<PreparedRuntimePlan | undefined>;
  startSession(args: {
    claim: RunDirClaim | undefined;
    env: Record<string, string>;
    onSession: (session: Session) => void;
  }): Promise<Session>;
  startWatchdog(session: Session): Watchdog;
}

export { bootIdentityGuard };

/** The daemon options the rig's resolved options set. */
function sessionArgs(r: ResolvedRigOptions) {
  return {
    dsp: r.dsp,
    startEmpty: r.startEmpty,
    mirror: r.mirror,
    ...(r.stallMs !== undefined ? { stallMs: r.stallMs } : {}),
  };
}

/** The daemon options of the device (its firmware image and daemon binary) with the rig's answer of the boot window. */
function deviceOptions(device: Device, r: ResolvedRigOptions) {
  return { ...options(device), ...(r.autoNo !== undefined ? { autoNo: r.autoNo } : {}) };
}

function defaultSteps(device: Device, r: ResolvedRigOptions): RigSteps {
  const target = { device, firmware: FIRMWARE[device] };
  // a fresh rig starts on the cached live card; a reusable one gets its cards from its baselines
  const cardFiles = () =>
    r.lifecycle === 'fresh'
      ? liveSessionFiles(device, r.runDir === 'cached' ? 'cached' : 'temporary', {
          blank: r.cards.initial === 'daemon',
          image: r.cards.cardImage,
          stableBlocks: r.cards.stableBlocks ?? LIVE_STABLE_BLOCKS,
        })
      : undefined;
  return {
    replayRequested: () => Boolean(process.env.DIGI_REPLAY),
    claimRunDir: () => claimRunDir(device),
    makeArtifacts: (scope) =>
      fs.mkdtempSync(path.join(os.tmpdir(), `digi-${scope.split(':')[0]!.replace(/\W+/g, '-')}-${device}-`)),
    async prepareImage(image, artifacts) {
      switch (image.source) {
        case 'daemon':
          return undefined;
        case 'oldest-core':
          return prepareRuntimePlanOldestCore(target, artifacts, artifacts, image.symbols);
        case 'patchExec':
          if (!image.exec)
            throw new Error(
              `${device} has no prebuilt images: the rig needs image.exec (kind patchExec) to build its image`,
            );
          return prepareOfflineWith(image.exec, target, artifacts, artifacts, image.symbols);
        case 'listed':
          return image.roots
            ? prepareRuntimePlanListedOffline(target, artifacts, artifacts, image.symbols, { modules: image.roots })
            : prepareRuntimePlanOffline(
                { ...target, runtime: { patchSet: image.patchSet } },
                artifacts,
                artifacts,
                image.symbols,
              );
      }
    },
    setupOnly: () => setupOnly(),
    prepareCards: async () => {
      await cardFiles()?.cardImage?.();
    },
    startSession: ({ claim, env, onSession }) =>
      Session.start({
        ...deviceOptions(device, r),
        ...sessionArgs(r),
        env,
        onSession,
        ...cardFiles(),
        ...(claim ? { runDir: claim.dir, snapshotDir: claim.snapshotDir } : {}),
        runtime: { patchSet: r.image.patchSet, reuse: r.lifecycle === 'reusable' },
      }),
    startWatchdog: (session) => startNoProgressWatchdog(session),
  };
}

/** State that outlives one daemon of a reusable fixture: a restart after a failed case makes a new watch over the same claims and overlays. */
export interface SharedWatchState {
  claims: RuntimeClaims;
  overlays: string[];
}

/** What the start sequence makes before the daemon runs: the artifacts, the image, the write watch and the daemon environment. */
export interface RigParts {
  readonly artifacts: string;
  readonly prepared: PreparedRuntimePlan | undefined;
  readonly watch: LifetimeSafetyWatch | undefined;
}

function refuseReplay(steps: RigSteps, r: ResolvedRigOptions, scope: string): void {
  if (!steps.replayRequested()) return;
  throw new Error(
    r.replay === 'refuse'
      ? `${scope}: DIGI_REPLAY is set and this rig does not serve traces: it would start a real emulator`
      : `${scope}: DIGI_REPLAY is set and this rig serves the trace through fresh(): it starts no emulator`,
  );
}

/** Steps 3 and 4 of the start sequence, for the daemon of a rig and for each daemon of a reusable fixture. */
async function prepareRigParts(
  steps: RigSteps,
  r: ResolvedRigOptions,
  scope: string,
  shared?: SharedWatchState,
): Promise<RigParts & { env: Record<string, string> }> {
  const artifacts = steps.makeArtifacts(scope);
  const prepared = await supervisor.step('ready', 'preparing the runtime image', () =>
    steps.prepareImage(r.image, artifacts),
  );
  if (prepared && r.image.hasRuntime) planSymbol(prepared.plan, 'DKRT_BOOT');
  // under `dk:dev --test` the daemon predates this run: the write watch it needs in its environment cannot be put there, so there is none
  const policy = new DaemonOwner().kept ? 'off' : r.safety.policy;
  const watchOutput = path.join(artifacts, 'writewatch.jsonl');
  const watch =
    prepared && r.image.hasRuntime && policy !== 'off'
      ? new LifetimeSafetyWatch({
          device: r.device,
          watchOutput,
          artifacts,
          policy,
          storeExtra: r.safety.storeExtra,
          ...shared,
        })
      : undefined;
  const watchEnv = watch && prepared ? runtimeWatchEnv(prepared.planFile, watchOutput) : {};
  record(artifacts, 'watch-environment', watchEnv);
  const userEnv = typeof r.env === 'function' ? r.env(prepared) : r.env;
  return {
    artifacts,
    prepared,
    watch,
    env: { ...watchEnv, ...(r.relaxFs ? { DIGI_COLD_RELAX_FS: '1' } : {}), ...userEnv },
  };
}

/** The checks after the daemon has closed: the safety report to the policy's hook, then the suite's evidence. */
async function afterCloseChecks(r: ResolvedRigOptions, watch: LifetimeSafetyWatch | undefined): Promise<void> {
  if (watch) r.safety.onClose?.(watch.afterClose());
  await r.evidence.afterClose?.();
}

/**
 * The start sequence of a rig, one place for what every session kind needs, in order:
 * 1. the replay guard: a trace replay never starts a real daemon unless the rig serves it;
 * 2. the run-dir claim (a reusable rig), released as failed if anything below fails;
 * 3. the artifacts directory and the image (a hang guard bounds the phases before the daemon has a socket);
 * 4. the write watch with its claims, built together (`LifetimeSafetyWatch`), and the daemon environment;
 * 5. the daemon, with the no-progress watchdog attached as soon as it is connected, timed as `session.startup`;
 * 6. a failed start stops the watchdog, closes the daemon keeping its diagnostics and gives the run dir back as failed.
 */
export async function startRig(
  steps: RigSteps,
  r: ResolvedRigOptions,
  scope: string,
  shared?: SharedWatchState,
): Promise<RigStart & { cleanup(failed: boolean): void; watchdog(): Watchdog | undefined }> {
  refuseReplay(steps, r, scope);
  if (new DaemonOwner().kept) throw new Error(keptTestRefusal(`${scope} (one runtime per daemon)`));
  const claim = r.runDir === 'claimed' ? steps.claimRunDir() : undefined;
  let session: Session | undefined;
  let watchdog: Watchdog | undefined;
  const context = { scope, device: r.device, session: randomUUID() };
  try {
    const { artifacts, prepared, watch, env } = await prepareRigParts(steps, r, scope, shared);
    if (steps.setupOnly()) {
      await steps.prepareCards();
      fileTemp(artifacts, false);
      throw new SetupOnlyStop(scope);
    }
    session = await timePhase(
      'session.startup',
      () =>
        steps.startSession({
          claim,
          env,
          onSession: (started) => {
            session = started;
            watchdog = steps.startWatchdog(started);
          },
        }),
      context,
    );
    return {
      session,
      artifacts,
      prepared,
      watch,
      context,
      watchdog: () => watchdog,
      cleanup: (failed) => {
        if (failed)
          for (const entry of session?.unverifiedSnapshots ?? []) fs.rmSync(entry, { recursive: true, force: true });
        claim?.release(failed);
        fileTemp(artifacts, failed);
      },
    };
  } catch (error) {
    watchdog?.stop();
    await session?.close({ preserveDiagnostics: true }).catch(() => undefined);
    claim?.release(true);
    throw error;
  }
}

/** Hooks of a reusable fixture. */
export interface RigFixtureHooks {
  /** After the image is prepared and before the daemon starts (the suite's own artifacts). */
  afterPrepare?: (parts: RigParts) => void;
  /** Without `cards.presets`: the image of the first card (the rig makes its baseline). Called again when a failed case restarts the daemon. */
  initialCard?: (session: Session) => Promise<string>;
  /** Wraps the rpc of each case's protocol session (a card rig refuses calls its paused daemon cannot answer). */
  protocolCall?: (call: EmuRpcCall, session: Session) => EmuRpcCall;
}

/** What a reusable fixture gives its suite wrapper. */
export interface RigFixture {
  /** Every case reloads a baseline in the one daemon. */
  readonly fixture: ReturnType<typeof reusableLifecycle>;
  /** The parts of the current daemon; throws before it is prepared. */
  parts(): RigParts;
  /** A baseline of `cards.presets` once the first daemon booted. */
  baseline(tag: string): RuntimeBaseline;
}

/** What the caller gives that the package cannot import: the runtime a trace replay serves (tests/regression owns the traces). */
export interface RigHost {
  replayRuntime?(device: Device): TestRuntime;
  /** Guest coverage (`DIGI_COVERAGE=1`): at each case end, before the next reload, it takes the window of the case from the daemon and writes the raw facts of it (a fresh rig: at `close`). It resolves nothing; the report does. */
  coverage?: { endCase(session: Session): Promise<void>; mark(session: Session): Promise<void> };
}

export interface RuntimeRig {
  readonly options: ResolvedRigOptions;
  /** The overlays exported at the case ends, shared by every daemon of the rig (the suite's evidence appends to it). */
  readonly overlays: string[];
  /** Runs the start sequence once. */
  start(): Promise<RigStart>;
  /**
   * The reusable lifecycle, one daemon for a test file: the start sequence's image, watch and environment, the baselines of `cards.presets`, the claims and
   * evidence at each case end and the checks after close. Registers the test hooks (call it inside the describe block).
   */
  reusable(hooks?: RigFixtureHooks): RigFixture;
  /**
   * The fresh lifecycle: one runtime on its own daemon, started on the cached live card with the daemon's patch set unless the image says otherwise.
   * Registers `beforeAll`, `afterEach` (a failed test keeps its diagnostics) and `afterAll` (call it inside the describe block). Under a trace replay a
   * rig with `replay: 'serve'` starts no daemon: every `runtime` read gives a runtime on the fake daemon of the trace (`replayed`).
   */
  fresh(): { readonly runtime: TestRuntime; readonly replayed: boolean };
  /** A fresh rig's daemon started now (a test that owns its lifetime): the runtime that `close` shuts down. */
  runtime(): Promise<TestRuntime>;
  /** A baseline of the card image for the reusable lifecycle: the prepared image, the boot identity guard and the options of the rig. */
  cardBaseline(cardImage: string, o?: { deliverExceptions?: boolean }): RuntimeBaseline;
  /** A trace replay serves this rig (`replay: 'serve'`). */
  readonly replaying: boolean;
  /** At a case end: the claims and emulator of the boot, then the suite's evidence, under one deadline. */
  endCase(runtime: RuntimeCase): Promise<void>;
  /** Idempotent: stops the watchdog, closes the daemon, checks the lifetime safety and gives the run dir back. A rig that never started closes to nothing. */
  close(): Promise<void>;
}

/**
 * One rig for every session kind that runs the runtime on an owned daemon. Two lifecycles: `fresh` (one case per daemon: the runtime tests, the conformance loads,
 * the input adapter) and `reusable` (one daemon, every case reloads a baseline: the FX suites and the card rig).
 */
export function runtimeRig(
  device: Device,
  scope: string,
  o: RigOptions = {},
  steps?: RigSteps,
  host: RigHost = {},
): RuntimeRig {
  const resolved = resolveRigOptions(device, o);
  const use = steps ?? defaultSteps(device, resolved);
  const shared: SharedWatchState = { claims: new RuntimeClaims(), overlays: [] };
  let started: (RigStart & { cleanup(failed: boolean): void; watchdog(): Watchdog | undefined }) | undefined;
  let starting: Promise<RigStart> | undefined;
  let closing: Promise<void> | undefined;
  let current: RigParts | undefined;
  let cancelPending: (() => void) | undefined;
  let cases = 0;
  const replaying = resolved.replay === 'serve' && use.replayRequested();
  const endCase = async (runtime: RuntimeCase) => {
    if (!current) throw new Error(`${scope}: the rig is not started`);
    const { watch, prepared } = current;
    const tag = `case-${++cases}`;
    if (watch && prepared) await watch.endCase(runtime.session, prepared.plan);
    await resolved.evidence.caseEnd?.(runtime, tag);
    if (host.coverage) await host.coverage.endCase(runtime.session);
  };
  const cardBaseline = (cardImage: string, o: { deliverExceptions?: boolean } = {}): RuntimeBaseline => {
    if (!current) throw new Error(`${scope}: the rig is not prepared`);
    const { prepared } = current;
    const { image } = resolved;
    if (image.source === 'listed' && image.roots && !prepared?.preparedImage)
      throw new Error('the explicit runtime plan lacks a prepared image identity');
    return {
      cardImage,
      preparedImage: prepared?.preparedImage,
      guard: bootIdentityGuard(prepared, image.hasRuntime),
      deliverExceptions: o.deliverExceptions ?? (resolved.deliverExceptions || undefined),
      initialButtons: resolved.initialButtons?.map(({ key, down }) => ({ code: button(key, device), down })),
      ...(resolved.relaxFs ? { relaxedReady: true } : {}),
      ...(resolved.hold ? { paused: true } : {}),
    };
  };
  const rig: RuntimeRig = {
    options: resolved,
    overlays: shared.overlays,
    replaying,
    cardBaseline,
    start() {
      if (starting) throw new Error(`${scope}: the rig was started already`);
      return (starting = startRig(use, resolved, scope, shared).then((result) => {
        current = result;
        if (host.coverage) result.session.coverageMark = () => host.coverage!.mark(result.session);
        return (started = result);
      }));
    },
    reusable(hooks = {}) {
      if (resolved.lifecycle !== 'reusable') throw new Error(`${scope}: reusable() needs lifecycle 'reusable'`);
      const { presets, inventory } = resolved.cards;
      let baselines = new Map<string, RuntimeBaseline>();
      const prepareBaseline = async (session: Session): Promise<RuntimeBaseline> => {
        if (presets && inventory) {
          const built = await presetBaselines(device, { presets, inventory }, current!.artifacts, current!.prepared);
          baselines = built.baselines;
          current!.watch?.addCardServices(built.services);
          const initial = baselines.get(resolved.cards.initialPreset ?? '');
          if (!initial) throw new Error(`${scope}: unknown initial preset ${String(resolved.cards.initialPreset)}`);
          return initial;
        }
        if (!hooks.initialCard)
          throw new Error(`${scope}: a reusable rig needs cards.presets and cards.inventory, or initialCard`);
        if (resolved.startEmpty) {
          const startup = await session.status();
          record(current!.artifacts, 'startup-empty', startup);
          expect(startup.firmware, 'the first baseline starts without firmware').toBeNull();
          expect(startup.cf, 'no ColdFire runtime exists before the first baseline').toBeUndefined();
        }
        return cardBaseline(await hooks.initialCard(session));
      };
      const fixture = reusableLifecycle(
        {
          ...deviceOptions(device, resolved),
          ...sessionArgs(resolved),
          patchSet: resolved.image.patchSet,
          protocolCall: hooks.protocolCall,
          runDirClaim: () => {
            refuseReplay(use, resolved, scope);
            return resolved.runDir === 'claimed' ? use.claimRunDir() : undefined;
          },
          env: async () => {
            const { env, ...parts } = await prepareRigParts(use, resolved, scope, shared);
            current = parts;
            console.info(`${scope}: safety artifacts:`, parts.artifacts);
            hooks.afterPrepare?.(parts);
            if (setupOnly()) {
              // preset cards are built without a session: do it, then stop where the daemon would start
              const { presets, inventory } = resolved.cards;
              if (presets && inventory)
                await presetBaselines(device, { presets, inventory }, parts.artifacts, parts.prepared);
              throw new SetupOnlyStop(`${scope} reusable rig`);
            }
            return env;
          },
        },
        {
          prepareBaseline,
          finishCase: endCase,
          tempDirs: () => (current ? [current.artifacts] : []),
          afterClose: async () => afterCloseChecks(resolved, current?.watch),
        },
        scope,
      );
      return {
        fixture,
        parts() {
          if (!current) throw new Error(`${scope}: the rig is not prepared`);
          return current;
        },
        baseline(tag) {
          const baseline = baselines.get(tag);
          if (!baseline) throw new Error(`unknown or unprepared route preset ${tag}`);
          return baseline;
        },
      };
    },
    async runtime() {
      if (resolved.lifecycle !== 'fresh') throw new Error(`${scope}: runtime() needs lifecycle 'fresh'`);
      const { session, context } = await rig.start();
      setTimingContext(session, { ...context, dsp: session.dsp });
      try {
        const dk = emulatorDk(session);
        cancelPending = () => dk.cancelPending();
        return withWaitApi({ session, dk, close: () => rig.close() }, undefined, { observer: true });
      } catch (err) {
        session.keepDiagnostics();
        await rig.close().catch(() => undefined);
        throw err;
      }
    },
    fresh() {
      if (resolved.lifecycle !== 'fresh') throw new Error(`${scope}: fresh() needs lifecycle 'fresh'`);
      let runtime: TestRuntime | undefined;
      let stopped = false;
      if (!replaying) {
        beforeAll(async () => {
          try {
            runtime = await rig.runtime();
          } catch (error) {
            if (!isSetupOnlyStop(error)) throw error;
            stopped = true;
          }
        });
        skipWhenStopped(() => stopped);
        afterEach((context) => {
          if (context.task.result?.state === 'fail') runtime?.session.keepDiagnostics();
        });
        afterAll(async () => {
          await rig.close();
        });
      }
      return {
        replayed: replaying,
        get runtime() {
          if (replaying) {
            if (!host.replayRuntime)
              throw new Error(`${scope}: the rig serves a trace and the host gave no replayRuntime`);
            return host.replayRuntime(device);
          }
          if (!runtime) throw new Error('runtime not started');
          return runtime;
        },
      };
    },
    endCase,
    close() {
      return (closing ??= (async () => {
        await starting?.catch(() => undefined);
        if (!started) return;
        const { session, watch } = started;
        started.watchdog()?.stop();
        const errors: unknown[] = [];
        // a fresh rig has one case: its window ends here (a reusable rig's end at each `endCase`)
        if (resolved.lifecycle === 'fresh' && host.coverage)
          try {
            await host.coverage.endCase(session);
          } catch (error) {
            errors.push(error);
          }
        try {
          await timePhase(
            'session.shutdown',
            async () => {
              cancelPending?.();
              await session.close();
            },
            started.context,
          );
        } catch (error) {
          errors.push(error);
        }
        try {
          await afterCloseChecks(resolved, watch);
        } catch (error) {
          errors.push(error);
        }
        started.cleanup(errors.length > 0);
        if (errors.length) throw aggregate(errors, 'rig shutdown or post-close evidence failed');
      })());
    },
  };
  return rig;
}
