import fs from 'node:fs';
import path from 'node:path';
import { nodeHeaderReader, repoRoot } from '@digi/test-support';
import { RuntimeEvents } from '@digi/dk-session';
import { serviceEntries } from '@digi/regression/runtime/card-builder.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { SYSTEM_PACKAGE_STORE_PATH, systemPackageFile } from '@digi/regression/runtime/system-package.ts';
import { emulatorDk } from '@digi/regression/runtime/waits.ts';
import { expect, test } from 'vitest';
import { rehash } from '../../../../runtime/core/tests/refusal/dkm-patch.ts';
import { waitForRuntime } from '../../src/firmware/default-modules-session.ts';
import { setupAfterFlash } from '../../src/firmware/flash-setup.ts';
import { hostInstallDeps, loadHostLibrary } from '../../src/modules/host-library.ts';
import { createNodeHost } from '../../src/node/node-host.ts';

/** The header word of a `.dks` that names the service ABI it was built for. */
const ABI_WORD = 0x3c;
const REMOTE = 'digikit/remote';
const IDS = [DEBUG_MODULE, REMOTE, 'digikit/freqshift', 'digikit/pluck', 'digikit/track-solo'];

/**
 * The state after a flash to another service ABI, on the firmware: the card has a package the core does not run and service files of another ABI. The
 * Workbench's own steps after a flash (`setupAfterFlash`) bring the services up, write the package and add the defaults. The order, the breaks, the
 * room and the selection rules are host tests; what only the firmware shows is that the next boot takes every selected module.
 */
cardRigs('update keeps the modules', { devices: ['dn2'], dsp: 'link', uploads: true, symbols: CARD_SYMBOLS }, (h) => {
  test('five selected modules, old package and services of another ABI: after the update all five are selected and loaded', async () => {
    const dir = fs.mkdtempSync(path.join(h.artifacts, 'old-card-'));
    const edited = (name: string, file: string, edit: (bytes: Buffer) => void) => {
      const bytes = fs.readFileSync(file);
      edit(bytes);
      const out = path.join(dir, path.basename(name));
      fs.writeFileSync(out, bytes);
      return { name, file: out };
    };
    const modules = IDS.map((id) => h.mod(id));
    const services = serviceEntries(
      h.device,
      modules.map((m) => m.file),
    ).map(({ name, file }) =>
      edited(name, file, (b) => {
        b.writeUInt32BE((b.readUInt32BE(ABI_WORD) ^ 1) >>> 0, ABI_WORD);
        rehash(b);
      }),
    );
    // a package the core does not run, as an older one after a flash: the boot is core-only
    const oldPackage = edited(SYSTEM_PACKAGE_STORE_PATH, systemPackageFile(), (b) => {
      b[b.length - 1]! ^= 1;
    });
    const paths = modules.map((m) => m.name);
    await h.boot(
      await h.card({ selection: paths, systemPackage: false, modules: [...modules, ...services, oldPackage] }),
    );
    await h.ready(true);

    // the restart runs on an emulator that runs free: the guest's reset boots on the daemon's clock
    await rpc(h.session, 'run.mode', { mode: 'free' });
    const session = emulatorDk(h.session);
    // as after a flash (`wb flash` connects when INFO answers): a boot that just started is still busy
    await waitForRuntime(session);
    const info = await session.info();
    const needs = nodeHeaderReader();
    const host = createNodeHost({ root: repoRoot(), libraryDir: path.join(repoRoot(), 'dist/modules') });
    const library = await loadHostLibrary(host.library, h.device, needs);
    const result = await setupAfterFlash({
      session,
      device: h.device,
      ids: [DEBUG_MODULE, REMOTE],
      modules: library.modules,
      deps: hostInstallDeps(library, needs),
      reader: needs,
      systemPackage: {
        runtime: info.runtime,
        bytes: fs.readFileSync(systemPackageFile()),
        // the host's planner (Rust) is not what this test is about: its core-only plan
        plan: async () => ['put', 'verify', 'restart', 'confirm_support'] as const,
      },
      limits: { bootTimeoutMs: 600_000, loadedTimeoutMs: 120_000 },
    });
    expect(result.ok ? 'ok' : `${result.step}: ${result.message}`).toBe('ok');
    // a module is loaded when its DSP part is too: the runtime's own event
    const events = new RuntimeEvents(session, session.clock);
    await events.listen({ fromBoot: true });
    await events.untilModulesActive(paths.length, { withinMs: 600_000 });
    expect((await session.loadStates()).map((m) => [m.name, m.state])).toEqual(
      paths.map((p) => [path.basename(p), 'ACTIVE']),
    );
  });
});
