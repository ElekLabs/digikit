import fs from 'node:fs';
import path from 'node:path';
import { fileHashHex, RuntimeEvents, type DkSession } from '@digi/dk-session';
import { nodeHeaderReader, PATCHKIT_WASM, repoRoot } from '@digi/test-support';
import { serviceEntries } from '@digi/regression/runtime/card-builder.ts';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { rpc } from '@digi/regression/runtime/guest-access.ts';
import { patchkit } from '@digi/regression/runtime/patchkit.ts';
import { cardPortFile } from '@digi/regression/runtime/service-files.ts';
import { SYSTEM_PACKAGE_STORE_PATH } from '@digi/regression/runtime/system-package.ts';
import { emulatorDk } from '@digi/regression/runtime/waits.ts';
import { expect, test, vi } from 'vitest';
import { updateCommand } from '../../../../tools/devtools/wb_update.mjs';
import { updateCardFiles } from '../../src/card/update.ts';
import { mayReplaceFiles } from '../../src/firmware/update-record.ts';
import { waitForRuntime } from '../../src/firmware/default-modules-session.ts';
import { restorePackage } from '../../src/firmware/package-restore.ts';
import { packageOffer } from '../../src/firmware/package-offer.ts';
import { PackageNotStartedError, updatePackage } from '../../src/firmware/package-update.ts';
import { hostInstallDeps, loadHostLibrary } from '../../src/modules/host-library.ts';
import { createNodeHost } from '../../src/node/node-host.ts';
import { PatchKit } from '../../src/patch/patchkit-core.ts';
import type { SystemPackage } from '../../src/runtime/activate-system-package.ts';
import { readSystemPackage } from '../../src/runtime/system-package-source.ts';

const IDS = ['digikit/debug', 'digikit/remote', 'test/dyn-fx-gain', 'test/sine', 'test/shortcut-demo'];

/** Today's package in its envelope, with the planner that the Workbench runs in the browser. */
async function todaysPackage(dir: string): Promise<SystemPackage> {
  const envelope = path.join(dir, 'system-package.bin');
  await patchkit(['syspkg', 'envelope', '--out', envelope], {});
  const kit = await PatchKit.create(
    new Uint8Array(fs.readFileSync(path.join(repoRoot(), PATCHKIT_WASM))),
    '{"ports":[],"modules":[]}',
  );
  return readSystemPackage(
    async () => new Uint8Array(fs.readFileSync(envelope)).buffer,
    async (input) => kit.systemPackagePlan(input),
  );
}

/**
 * An update without a flash from the oldest listed release: its core, package, services and modules (workspace:oldest-core-image). The order and the
 * breaks are host tests; what only the firmware shows is that the old core does the renames without a package, counts a failed start, and boots what
 * the update and the way back leave on the card.
 */
// `sharc`: the daemon's DSP link responder reads its windows from what the modules build now, which the image of an old core is not, and two of the
// five modules have a DSP part.
const options = {
  oldestCore: true,
  dsp: 'sharc',
  uploads: true,
  symbols: CARD_SYMBOLS,
} as const;

cardRigs('update without a flash', options, (h) => {
  test('five modules of the old release: a package that does not start and the way back, then the update', async () => {
    const release = (name: string) => path.join(repoRoot(), 'dist/bytes/oldest-core', `${h.device}.card.${name}`);
    const dir = fs.mkdtempSync(path.join(h.artifacts, 'release-'));
    /** A file of the old release under its own name, so that the card helpers read it like a packed one. */
    const old = (name: string) => {
      const file = path.join(dir, name);
      fs.copyFileSync(release(name), file);
      return file;
    };
    // the release has the same ids, kinds and needs as today's build: paths and service names are read from today's packs
    const built = IDS.map((id) => h.mod(id));
    const modules = IDS.map((id, i) => ({ name: built[i]!.name, file: old(`${id.split('/')[1]}.dkm`) }));
    // the card helpers read a module's needs from the list beside its file
    for (const [i, { file }] of modules.entries())
      fs.copyFileSync(built[i]!.file.replace(/dkm$/, 'services.json'), file.replace(/dkm$/, 'services.json'));
    const services = serviceEntries(
      h.device,
      built.map((m) => m.file),
    ).map(({ name, file }) => ({ name, file: old(path.basename(file)) }));
    const port = { name: cardPortFile(h.device).name, file: old('port.dkport') };
    const oldPackage = { name: SYSTEM_PACKAGE_STORE_PATH, file: old('system.dksp') };
    const paths = modules.map((m) => m.name);
    await h.boot(
      await h.card({
        selection: paths,
        systemPackage: false,
        modules: [...modules, ...services, port, oldPackage],
      }),
    );
    await h.ready();
    // the restarts run on an emulator that runs free: the guest's reset boots on the daemon's clock
    await rpc(h.session, 'run.mode', { mode: 'free' });
    const session = emulatorDk(h.session);
    await waitForRuntime(session);

    const allActive = async (s: DkSession) => {
      // a module is loaded when its DSP part is too: the runtime's own event
      const events = new RuntimeEvents(s, s.clock);
      await events.listen({ fromBoot: true });
      await events.untilModulesActive(paths.length, { withinMs: 600_000 });
      return (await s.loadStates()).map((m) => [m.name, m.state]);
    };
    const active = paths.map((p) => [path.basename(p), 'ACTIVE']);
    expect(await allActive(session), 'the old release runs').toEqual(active);

    const needs = nodeHeaderReader();
    const host = createNodeHost({ root: repoRoot(), libraryDir: path.join(repoRoot(), 'dist/modules') });
    const library = await loadHostLibrary(host.library, h.device, needs);
    const today = await todaysPackage(dir);
    const update = (pkg: SystemPackage) =>
      updatePackage({
        session,
        pkg,
        check: () => {},
        updateCardFiles: (replacing) =>
          updateCardFiles({
            session,
            reader: needs,
            load: async () => ({ library: library.modules, failed: [], deps: hostInstallDeps(library, needs) }),
            mayReplace: replacing ? async () => true : mayReplaceFiles(session),
            brought: replacing && pkg,
            replacing,
          }),
      });

    // a package whose body does not match its header: the core does not start it
    const broken = today.bytes.slice();
    broken[broken.length - 1]! ^= 1;
    await expect(update({ ...today, bytes: broken })).rejects.toThrow(PackageNotStartedError);
    await restorePackage({ session, check: () => {} });
    expect(await allActive(session), 'the old release runs again').toEqual(active);

    // a selected module with no file: the new package runs and one module does not load, so the old files stay
    await session.select([...paths, 'modules/missing.dkm']);
    const restart = vi.spyOn(session, 'restart');
    const done = await update(today);
    expect(restart, 'one restart').toHaveBeenCalledOnce();
    expect(done.lines.at(-1)).toBe('System package verified and active.');
    const loaded = (await allActive(session)).slice(0, paths.length);
    expect(loaded, 'the five modules are selected and loaded').toEqual(active);
    expect(await packageOffer(session, today), 'the old files are kept').toMatchObject({ back: true, remove: true });
    // `wb transfer update --remove-old`, which is Remove Old Files; the card takes the deletes, folders among them
    const fail = (message: string) => {
      throw new Error(message);
    };
    expect(await updateCommand({ host, root: repoRoot(), session, opts: { removeOld: true }, fail })).toBe(0);
    expect(await packageOffer(session, today)).toMatchObject({ back: false, remove: false });
    expect((await session.info()).package, "today's package answers, and says which file runs").toMatchObject({
      runtime: today.runtime,
      fileHash: fileHashHex(today.bytes),
    });
    expect(
      (await session.list()).filter((e) => e.path.startsWith('digikit/update')),
      'nothing is left of the update',
    ).toEqual([]);
  }, 3_600_000);
});
