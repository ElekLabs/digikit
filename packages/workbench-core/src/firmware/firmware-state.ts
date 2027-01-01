// The state of the Firmware page for the life of the window, and the actions on it (the page is FirmwarePage.tsx; the rules are in
// firmware-core.ts, the run in firmware-flow.ts). Signals, so the desktop app keeps a half-finished flash screen while another page is shown.
import { createSignal, untrack } from 'solid-js';
import { fmtVersion } from '@digi/dk-session';
import type { DeviceRecord } from '@digi/devices/vite';
import { registry } from '../data/device-profiles.ts';
import { JobBusyError, type JobHandle } from '../jobs/jobs.ts';
import { identify } from '../patch/identify.ts';
import { sha256Hex } from '../runtime/local-inputs.ts';
import type { TransferApp } from '../transfer/app.ts';
import type { DefaultModulesApp } from './default-modules-state.ts';
import type { FirmwareEnv } from './env.ts';
import { provision, type ProvisionTarget } from './provisioner.ts';
import { CardFilesError } from '../runtime/activate-system-package.ts';
import { cardUpdateLines } from '../card/update.ts';
import type { InstallOutcome } from './module-installer.ts';
import { selectionLostText, type BootSelection } from '../transfer/boot-selection.ts';
import { eventText, type TransferEvent } from '../transfer/transfer-core.ts';
import {
  IDLE,
  deviceNameOf,
  imageFileName,
  isDeviceId,
  leavesRuntime,
  modelOfPort,
  progressView,
  refusalText,
  running,
  type DeviceFacts,
  type DeviceState,
  type FlashRoute,
  type FlashState,
  type PrepareState,
  canTakeBack,
} from './firmware-core.ts';
import { flashCloseWarning } from './close-warning.ts';
import { runFlash, runRpcFlash } from './firmware-flow.ts';
import { createFirmwareOps } from './firmware-ops.ts';
import { errorText } from '@digi/error-text';

const MAX_BYTES = 16 * 1024 * 1024;

/** A flash that stopped or failed: the job around it ends with `message`, and the page shows `state`. */
class FlashEnded extends Error {
  readonly state: Extract<FlashState, { phase: 'failed' | 'stopped' }>;
  constructor(state: Extract<FlashState, { phase: 'failed' | 'stopped' }>, message: string) {
    super(message);
    this.state = state;
  }
}

export function createFirmwareState({
  env,
  transfer,
  defaults,
}: {
  env: FirmwareEnv;
  transfer: TransferApp;
  defaults: DefaultModulesApp;
}) {
  const { target } = transfer.target;
  const { asked, noteConnection } = transfer.connection;
  const { askDevice, portOps, rpcPortOps } = createFirmwareOps(env, transfer);
  const [prepared, setPrepared] = createSignal<PrepareState>({ kind: 'none' });
  const [restore, setRestoreSignal] = createSignal(false);
  const [device, setDevice] = createSignal<DeviceState>({ kind: 'checking' });
  const [ack, setAck] = createSignal(false);
  const [run, setRun] = createSignal<FlashState>(IDLE);
  const [notice, setNotice] = createSignal('');
  /** How the image gets to the device: the MidiRpc route (default), or the old OS UPGRADE menu route (a small fallback on the page). */
  const [route, setRouteSignal] = createSignal<FlashRoute>('rpc');

  function setRoute(next: FlashRoute): void {
    if (running(run())) return;
    setRouteSignal(next);
    setRun(IDLE);
    setAck(false);
  }

  let file: { name: string; bytes: Uint8Array; record: DeviceRecord | undefined } | undefined;
  let preparing = 0;
  /** Ticket of the newest file pick: a slow older pick must not overwrite a newer one. */
  let choosing = 0;
  /** The device record of the chosen file, from its sha256 against the registry; undefined when no file is chosen or patchkit has to decide. */
  const [fileDevice, setFileDevice] = createSignal<DeviceRecord | undefined>(undefined);

  /** Patch and check the picked file (again for another mode). A newer request makes the older answer unused. */
  async function prepare(): Promise<void> {
    if (!file) return;
    const mine = ++preparing;
    const { name, bytes, record } = file;
    if (record && !record.patchSets.device && !restore()) {
      setPrepared({
        kind: 'error',
        name,
        message: `There is no hardware image for the ${record.name} yet: its patched firmware runs only in the emulator. Restore stock still works.`,
      });
      return;
    }
    if (record && env.offersPatched && !env.offersPatched(record.id) && !restore()) {
      setPrepared({
        kind: 'error',
        name,
        message: `This site does not offer a patched image for the ${record.name} yet: the hardware route is not proven. Restore stock still works.`,
      });
      return;
    }
    setPrepared({ kind: 'working', name });
    try {
      // a device without a boot screen patch set gets the plain device set, whatever the stored toggle says
      const patchSet = record && !record.patchSets['device-introblank'] ? 'device' : defaults.patchSet();
      const p = await env.prepare(bytes, restore(), patchSet);
      if (mine !== preparing) return;
      setPrepared({ kind: 'ready', name, size: bytes.length, p });
    } catch (e) {
      if (mine !== preparing) return;
      setPrepared({ kind: 'error', name, message: refusalText(errorText(e)) });
    }
  }

  /** The user picked (or dropped) a file. */
  async function chooseFile(picked: File | undefined): Promise<void> {
    if (!picked || running(run())) return;
    const mine = ++choosing;
    setRun(IDLE);
    setAck(false);
    if (picked.size > MAX_BYTES) {
      file = undefined;
      setFileDevice(undefined);
      setPrepared({
        kind: 'error',
        name: picked.name,
        message: 'That file is too large for a firmware update (the limit is 16 MB).',
      });
      return;
    }
    const bytes = new Uint8Array(await picked.arrayBuffer());
    if (mine !== choosing) return;
    const hash = await sha256Hex(bytes);
    if (mine !== choosing) return;
    const id = identify(hash)?.device;
    const record = id === undefined ? undefined : registry.get(id);
    file = { name: picked.name, bytes, record };
    setFileDevice(record);
    await prepare();
  }

  function setRestore(on: boolean): void {
    if (running(run())) return;
    setRestoreSignal(on);
    setRun(IDLE);
    void prepare();
  }

  /** The Custom boot screen toggle: the patch gets core/introblank (or not) and the file is prepared again. */
  function setCustomBoot(on: boolean): void {
    if (running(run())) return;
    defaults.setCustomBootScreen(on);
    setRun(IDLE);
    void prepare();
  }

  /** Look at the selected port: the model, the OS version, the runtime. Feeds the connection indicator too. */
  async function probeDevice(): Promise<void> {
    if (running(run())) return;
    const t = target();
    if (t.kind === 'emulator' && env.emulatorFlash) {
      if (device().kind !== 'connected') setDevice({ kind: 'checking' });
      try {
        const result = await env.emulatorFlash.probe(transfer.target.bindSession());
        if (!running(run()) && target() === t) setDevice(result);
      } catch (e) {
        if (!running(run()) && target() === t) setDevice({ kind: 'none', why: errorText(e) });
      }
      return;
    }
    if (t.kind !== 'midi') {
      const why =
        t.kind === 'emulator'
          ? 'The emulator is not flashed from this page. Pick the MIDI port of a device under Target.'
          : ((await transfer.env.targets.whyNone?.()) ??
            'No MIDI port. Connect the device by USB, set its USB mode to MIDI, then pick it under Target.');
      setDevice({ kind: 'none', why });
      noteConnection({ type: 'lost', reason: why });
      return;
    }
    if (device().kind !== 'connected') setDevice({ kind: 'checking' });
    try {
      const a = await asked(() => askDevice());
      if (running(run()) || target().kind !== 'midi') return;
      const model = isDeviceId(a.model ?? '') ? a.model : modelOfPort(a.port);
      const facts: DeviceFacts = {
        port: a.port,
        model,
        ...(a.os ? { os: a.os } : {}),
        ...(a.runtime ? { runtime: a.runtime } : {}),
        ...(a.imageId !== undefined ? { imageId: a.imageId } : {}),
      };
      setDevice({ kind: 'connected', d: facts });
      noteConnection({
        type: 'answered',
        device: {
          id: model ?? '',
          name: model ? deviceNameOf(model) : 'MIDI device',
          ...(a.os ? { os: a.os } : {}),
          ...(a.runtime ? { runtime: a.runtime } : {}),
        },
      });
    } catch (e) {
      if (running(run())) return;
      setDevice({ kind: 'lost', reason: e instanceof Error ? e.message.split('\n')[0]! : String(e) });
    }
  }

  /** The target changed: the old reading is not shown. */
  function forgetDevice(): void {
    setDevice({ kind: 'checking' });
    setAck(false);
  }

  let controller: AbortController | undefined;

  /** Send the image. The caller has checked `canFlash`. */
  async function startFlash(): Promise<void> {
    const prep = prepared();
    const t = target();
    const emulator = t.kind === 'emulator' ? env.emulatorFlash : undefined;
    if (prep.kind !== 'ready' || (t.kind !== 'midi' && !emulator) || running(run())) return;
    const p = prep.p;
    const log = env.log;
    const what = p.restore ? 'restore' : 'flash';
    const flashRoute = route();
    const fileChoice = choosing;
    const rpc = !!emulator || flashRoute === 'rpc';
    const destination = t.kind === 'midi' ? t.port : 'Emulator';
    let final: FlashState = IDLE;
    // When the page is left while the image is sent (on the site: the browser leaves the page) the flash is cancelled, and the device gets End with
    // commit 0 and keeps its flash. Besides its Cancel button, an emulator flash is also cancelled when the workspace lets the emulator go
    // (Change Firmware, Locate Firmware, New from Firmware: session/holds.ts `stopHolds`).
    const closing = () => {
      if (canTakeBack(run())) cancelFlash();
    };
    const unregister = env.onPageLeave({ left: closing });
    try {
      const flash = async (job: JobHandle, targetJob?: JobHandle): Promise<FlashState> => {
        controller = new AbortController();
        const { signal } = controller;
        const initialBinding = transfer.target.bindSession();
        const where = emulator ? 'emulator' : 'device';
        let selected: BootSelection | undefined;
        /** What the result says of the modules: those the boot did not load, and the entries the update did not keep. */
        const reportModules = async (lines: string[]) => {
          const lost =
            selected?.kind === 'known'
              ? selectionLostText(selected, await transfer.backend.bootSelection(where))
              : undefined;
          for (const text of [await transfer.backend.notLoaded(where), lost]) {
            if (!text) continue;
            lines.push(text);
            log({ level: 'error', text });
          }
        };
        let committed = false;
        const startedMs = performance.now();
        if (emulator)
          setRun({ phase: 'sending', sent: 0, total: p.image.length, startedMs, nowMs: startedMs, unit: 'bytes' });
        log({
          level: 'info',
          text: `${what} ${p.device} OS ${p.os} to ${destination}: ${rpc ? `${p.image.length} bytes (MidiRpc)` : `${p.ends.length} messages (OS UPGRADE menu)`}`,
        });
        setNotice('');
        defaults.installer.resetPostRun();
        const warn = (s: FlashState) =>
          job.warnOnClose?.(flashCloseWarning(s, { emulator: !!emulator, setup: leavesRuntime(p) }));
        warn(IDLE);
        const report = (s: FlashState): void => {
          warn(s);
          if (emulator && s.phase === 'rebooting' && !committed) {
            committed = true;
            controller = undefined;
            job.disableCancel?.();
            targetJob?.disableCancel?.();
          }
          if (s.phase === 'done' && (emulator || env.systemPackage) && leavesRuntime(p)) return;
          setRun(s);
          if (s.phase === 'sending') {
            const v = progressView(s);
            job.progress(v.fraction, v.text);
          } else if (s.phase === 'rebooting' && s.stage === 'asking' && s.setup) {
            job.progress(s.setup.fraction, s.setup.text);
          } else job.progress(undefined, s.phase === 'rebooting' ? 'restarting' : undefined);
        };
        try {
          const pkg = leavesRuntime(p) ? await env.systemPackage?.() : undefined;
          if (leavesRuntime(p)) selected = await transfer.backend.bootSelection(where);
          initialBinding.check();
          signal.throwIfAborted();
          if (prepared() !== prep || route() !== flashRoute || choosing !== fileChoice)
            throw new Error('The firmware or flash route changed. Review your selection and try again.');
          if (pkg && fmtVersion(pkg.runtime) !== p.runtime)
            throw new Error('The Workbench system package version differs from the prepared firmware.');
          if (emulator) {
            const result = await emulator.flash(initialBinding, p, signal, report);
            const flashed = result.state;
            if (flashed.phase === 'done' && leavesRuntime(p)) {
              const sinceMs = performance.now();
              const progress = (fraction: number | undefined, text: string) =>
                report({
                  phase: 'rebooting',
                  rpc: true,
                  stage: 'asking',
                  sinceMs,
                  nowMs: performance.now(),
                  setup: { fraction, text },
                });
              try {
                initialBinding.check();
                const done = await provision(
                  provisionTarget(p.device, 'emulator', {
                    check: initialBinding.check,
                    session: () => initialBinding.session(),
                    beforeRestart: result.beforePackageRestart,
                    progress,
                  }),
                  defaults.installer,
                  {
                    device: p.device,
                    where: 'emulator',
                    systemPackage: pkg && {
                      read: async () => pkg,
                      identity: { device: p.device, imageId: p.imageId },
                      done: (changed) => flashed.lines.push(packageLine(changed)),
                    },
                    defaults: true,
                  },
                );
                flashed.lines.push(...done.cardLines, ...defaultWarnings(done.defaults));
                await reportModules(flashed.lines);
              } catch (e) {
                notePackageFailure(flashed, e);
              }
            }
            setRun(flashed);
            return flashed;
          }
          const ops = rpc ? rpcPortOps() : portOps();
          let flashed: FlashState;
          try {
            flashed =
              'machine' in ops ? await runRpcFlash(ops, p, signal, report) : await runFlash(ops, p, signal, report);
          } finally {
            transfer.target.finishRawTransport();
          }
          if (flashed.phase !== 'done' || !pkg) return flashed;
          try {
            const binding = transfer.target.bindSession();
            if (binding.target.kind !== 'midi' || binding.target.port !== ops.port)
              throw new Error('The selected target changed.');
            const done = await provision(
              provisionTarget(p.device, 'device', {
                check: binding.check,
                session: () => binding.session(),
                signal,
                progress: job.progress,
              }),
              defaults.installer,
              {
                device: p.device,
                where: 'device',
                systemPackage: {
                  read: async () => pkg,
                  identity: { device: p.device, imageId: p.imageId },
                  done: (changed) => {
                    flashed.lines.push(packageLine(changed));
                    setRun(flashed);
                  },
                },
                defaults: true,
              },
            );
            flashed.lines.push(...done.cardLines, ...defaultWarnings(done.defaults));
            await reportModules(flashed.lines);
            setRun(flashed);
          } catch (e) {
            notePackageFailure(
              flashed,
              signal.aborted ? 'Setup was stopped. The package may already be on the card.' : e,
            );
            setRun(flashed);
          }
          return flashed;
        } catch (e) {
          if (emulator && !committed && signal.aborted) {
            const stopped: FlashState = {
              phase: 'stopped',
              reason: 'cancelled',
              sent: 0,
              total: p.image.length,
              unit: 'bytes',
              message: 'Cancelled before flashing.',
            };
            setRun(stopped);
            return stopped;
          }
          const failed: FlashState = {
            phase: 'failed',
            code: 'send',
            message: errorText(e),
          };
          setRun(failed);
          return failed;
        } finally {
          controller = undefined;
        }
      };
      // a flash that did not finish ends its job as failed (or cancelled): `runJob` writes that line; the state rides on the error to the page
      const work = async (job: JobHandle, targetJob?: JobHandle): Promise<FlashState> => {
        const state = await flash(job, targetJob);
        if (state.phase === 'failed') throw new FlashEnded(state, state.message);
        if (state.phase === 'stopped')
          throw new FlashEnded(
            state,
            `stopped after ${state.sent} of ${state.total} ${state.unit ?? 'messages'}: ${state.message}`,
          );
        return state;
      };
      const label = emulator && p.restore ? 'Restoring stock firmware' : 'Flashing firmware';
      const lockedTarget = (emulatorJob?: JobHandle) =>
        transfer.jobs.runJob(label, { group: 'target', writesFlash: true, cancel: cancelFlash }, (job) =>
          untrack(() => work(emulatorJob ?? job, emulatorJob && job)),
        );
      final = emulator
        ? await transfer.jobs.runJob(label, { group: 'emulator', writesFlash: true, cancel: cancelFlash }, lockedTarget)
        : await lockedTarget();
    } catch (e) {
      if (e instanceof FlashEnded) final = e.state;
      else if (e instanceof JobBusyError) {
        final = { phase: 'failed', code: 'send', message: 'a transfer is running; wait for it' };
        setRun(final);
        // refused before it began: `runJob` wrote no line for it
        log({ level: 'error', text: `${what} failed: ${final.message}` });
      } else throw e;
    } finally {
      unregister();
    }
    setAck(false);
    // the device is another device now (or the same one, restarted): read it again
    void probeDevice();
    if (final.phase === 'done')
      log({ level: 'info', text: `${what} done: ${final.message}`, detail: final.lines.join('\n') });
    if (!emulator && final.phase === 'done' && leavesRuntime(p) && !env.systemPackage)
      await provision(
        provisionTarget(p.device, 'device', {
          check: () => {},
          session: () => Promise.reject(new Error('no system package step')),
        }),
        defaults.installer,
        { device: p.device, where: 'device', defaults: true },
      );
  }

  function notePackageFailure(flashed: Extract<FlashState, { phase: 'done' }>, e: unknown): void {
    const message =
      e instanceof CardFilesError
        ? `${e.message} The system package was not written. Open Transfer and press Install System Package.`
        : `System package setup failed. ${errorText(e)} If the target is still core-only, choose Transfer → Modules → Install System Package. Otherwise check the device and restart it.`;
    flashed.lines.push(message);
    env.log({ level: 'error', text: message });
  }

  const defaultWarnings = (outcome: InstallOutcome): string[] => (outcome.kind === 'done' ? outcome.warnings : []);

  const packageLine = (changed: boolean): string =>
    changed ? 'System package verified and active.' : 'System package already active.';

  /** What the Provisioner needs of the runtime that is up: the page's log and the card's service refresh. */
  const provisionTarget = (
    device: string,
    where: 'device' | 'emulator',
    own: Pick<ProvisionTarget, 'check' | 'session'> & Partial<ProvisionTarget>,
  ): ProvisionTarget => ({
    progress: () => {},
    refreshServices: (stop) => transfer.backend.refreshServices(device, () => {}, where, stop),
    updateCardFiles: async (pkg, progress) => {
      const note = (text: string) => progress(undefined, text);
      const onEvent = (e: TransferEvent) => note(eventText(e));
      return cardUpdateLines(await transfer.backend.updateCardFiles(pkg, onEvent, where, note, own.signal));
    },
    log: env.log,
    controllerStatus: where === 'emulator' ? env.emulatorFlash?.status : undefined,
    ...own,
  });

  function cancelFlash(): void {
    controller?.abort();
  }

  /** Back to the start after a stopped or finished run. */
  function resetRun(): void {
    if (running(run()) || defaults.installer.postWorking()) return;
    setRun(IDLE);
    defaults.installer.resetPostRun();
  }

  /** Give the user the image as a file. */
  async function downloadImage(): Promise<void> {
    const prep = prepared();
    if (prep.kind !== 'ready') return;
    try {
      const where = await env.saveImage(imageFileName(prep.p), prep.p.image);
      setNotice(where ? `Saved ${where}` : '');
      if (where) env.log({ level: 'info', text: `saved the image: ${where}` });
    } catch (e) {
      setNotice(`Could not save the file: ${errorText(e)}`);
    }
  }

  /** The site: open the patched image in the emulator page. */
  async function runInEmulator(): Promise<void> {
    const prep = prepared();
    const open = env.runInEmulator;
    if (prep.kind !== 'ready' || !open) return;
    try {
      await open(imageFileName(prep.p), prep.p.device, prep.p.image);
    } catch (e) {
      setNotice(`Could not pass the file to the emulator: ${errorText(e)}`);
    }
  }

  return {
    prepared,
    fileDevice,
    setPrepared,
    restore,
    setRestore,
    device,
    ack,
    setAck,
    run,
    notice,
    route,
    setRoute,
    chooseFile,
    setCustomBoot,
    probeDevice,
    forgetDevice,
    startFlash,
    cancelFlash,
    resetRun,
    downloadImage,
    runInEmulator,
  };
}
export type FirmwareState = ReturnType<typeof createFirmwareState>;
