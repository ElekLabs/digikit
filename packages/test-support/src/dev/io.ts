import fs from 'node:fs';
import path from 'node:path';
import { registry } from '@digi/devices/node';
import { daemonBinary, FIRMWARE, snapshotStore } from '../emulator/devices.ts';
import type { DspMode } from '../session-policy.ts';
import { closureOf, readManifest } from '../emulator/module-manifests.ts';
import type { Device } from '../firmware-inputs.ts';
import { Session } from '../device/session.ts';
import { patchkit } from '../rig/patchkit-exec.ts';
import { fileLogMemory, saveFullLog } from '@digi/workbench-core/node/log-check-files.ts';
import { DEBUG_MODULE } from '@digi/dk-session';
import { moduleArtifact } from '../rig/module-artifact.ts';
import { moduleStorePathOf } from '../module-path.ts';
import { buildDevCard } from './card.ts';
import { emulatorDk } from '../rig/waits.ts';
import { safeBootAction } from './safe-boot.ts';
import { devEmuOf } from './emu.ts';
import { answers, IDLE_EXIT_SECONDS, lockRunDir, quitDaemon } from './kept.ts';
import { coreLibrary, daemonIdentity, devRunsRoot, runDirName } from './request.ts';
import type { DevIo } from './run.ts';

const binaryOf = (device: Device): string | undefined => {
  try {
    return daemonBinary(device);
  } catch {
    return undefined; // not built: the key is empty and the boot says what to build
  }
};

const sessionOptions = (device: Device, dsp: DspMode) => ({
  device,
  firmware: FIRMWARE[device as keyof typeof FIRMWARE],
  dsp,
});

/** The emulator of a daemon that already runs in RUNDIR, over a session that lets it go on detach. */
export async function attachDevEmu(runDir: string, device: Device, dsp: DspMode) {
  const session = await Session.attach({ ...sessionOptions(device, dsp), runtime: {} }, runDir);
  return devEmuOf(session, dsp);
}

/** The real effects of the dev loop: patchkit, the module manifests, the daemons and the card cache. */
export function realIo(): DevIo {
  return {
    manifest: (id) => readManifest(id),
    storePath: (id, bytes) => moduleStorePathOf(id, bytes),
    prebuilt(id, device) {
      if (id !== DEBUG_MODULE) return undefined;
      return moduleArtifact(device, id);
    },
    // dk:dev reads the sets directly: no Nx task declares them here, so the guard of rig/declared-patch-sets.ts does not apply
    patchSets: (device) => registry().get(device).patchSets,
    closure: (roots) => closureOf(roots),
    async patchkit(args) {
      try {
        const { stdout } = await patchkit(args);
        return { stdout };
      } catch (error) {
        const e = error as { stderr?: string; stdout?: string; message?: string };
        throw new Error(
          `patchkit ${args[0]}: ${(e.stderr || e.stdout || e.message || '').trim().replace(/^patchkit: /, '')}`,
          { cause: error },
        );
      }
    },
    runDirFor: (request, dsp) =>
      path.join(
        devRunsRoot(),
        runDirName(request, dsp, daemonIdentity(binaryOf(request.device), coreLibrary(request.device))),
      ),
    workDir(runDir) {
      const dir = path.join(runDir, 'pack');
      fs.rmSync(dir, { recursive: true, force: true });
      fs.mkdirSync(dir, { recursive: true });
      return dir;
    },
    root: devRunsRoot(),
    lock: (runDir, onWait) => lockRunDir(runDir, onWait),
    answers,
    quit: quitDaemon,
    async attach(runDir, request, dsp) {
      if (!(await answers(runDir))) return undefined;
      return attachDevEmu(runDir, request.device, dsp);
    },
    async boot({ request, dsp, runDir, patchSet, cardImage }) {
      const binary = daemonBinary(request.device);
      const snapshotDir = snapshotStore(binary, request.device);
      if (snapshotDir) fs.mkdirSync(snapshotDir, { recursive: true });
      const session = await Session.start({
        ...sessionOptions(request.device, dsp),
        binary,
        runDir,
        snapshotDir,
        runtime: { patchSet },
        cardImage: async () => cardImage,
        kept: { idleExitSeconds: IDLE_EXIT_SECONDS },
      });
      const emu = devEmuOf(session, dsp);
      // A runtime that refuses the system package boots core-only and answers E_PROTO to MODULES later; core-only has no debug module to read
      // the refusal, so the boot itself fails here and the daemon ends. Any other safe level fails too, but the daemon stays to be inspected.
      const verdict = safeBootAction(request.device, await emulatorDk(session).info());
      if (verdict.action === 'fail-stop') await emu.stop();
      if (verdict.action !== 'continue') throw new Error(verdict.message);
      return emu;
    },
    buildCard: (device, plan) => buildDevCard(device, plan),
    logMemory: (runDir) => fileLogMemory(path.join(runDir, 'log-position.json')),
    saveLog: saveFullLog,
    now: () => Date.now(),
    log: (line) => console.error(line),
  };
}
