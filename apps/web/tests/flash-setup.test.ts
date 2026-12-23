// The setup after a command line flash (packages/workbench-core/src/firmware/flash-setup.ts): the Provisioner's order over the fake device, with the real
// install, refresh and restart. What the owner decides: which step stops the run, what stays on the card, what the confirmation says.
import assert from 'node:assert/strict';
import { DkSession } from '@digi/dk-session';
import { FakeDevice } from '@digi/test-support/fakedevice';
import { beforeEach, expect, test } from 'vitest';
import { setupAfterFlash } from '@digi/workbench-core/firmware/flash-setup.ts';
import { libraryModule } from '@digi/workbench-core/modules/dktransfer.ts';
import { setFitReader } from '@digi/workbench-core/modules/fit.ts';
import { FW, depsOf, everythingFits, headers, needing, needsOf, service } from './support/dkm.ts';

setFitReader(everythingFits);

/** A device whose runtime lists a module by its id once the selection boots (the fake names them `mod:<path>`). */
class Booting extends FakeDevice {
  idsByPath = new Map<string, string>();
  override boot(): void {
    super.boot();
    this.loaded = this.selection.map((p) => this.idsByPath.get(p) ?? p);
  }
}

async function rig(ids: string[]) {
  const dev = new Booting();
  dev.bootReports = true; // a restart is judged from the INFO boot report
  dev.imageId = '1122334455667788';
  dev.svcAbi = 0;
  dev.fwId = FW;
  const fx = service('fx');
  const modules = [];
  for (const id of ids) {
    const m = (await libraryModule(headers, needing(id, id === 'digikit/debug' ? ['fx'] : []), needsOf))!;
    dev.idsByPath.set(m.path, id);
    modules.push(m);
  }
  dev.files.set('services/fx.dks', Buffer.from('the build before the flash'));
  const session = new DkSession(dev, { timeoutMs: 20, retries: 1 });
  return { dev, session, modules, deps: depsOf([fx]), fx };
}

beforeEach(() => setFitReader(everythingFits));

test('the services are replaced, the modules uploaded and selected, one restart, and the modules are confirmed loaded', async () => {
  const ids = ['digikit/debug', 'digikit/remote'];
  const { dev, session, modules, deps, fx } = await rig(ids);
  const r = await setupAfterFlash({
    session,
    device: 'dt2',
    ids,
    modules,
    deps,
    reader: headers,
  });
  if (!r.ok) throw new Error(`setup failed at ${r.step}: ${r.message}`);
  assert.deepEqual(r.replacedServices, ['services/fx.dks']);
  assert.deepEqual(dev.files.get('services/fx.dks'), fx.bytes);
  assert.deepEqual(r.confirmed, ids);
  assert.deepEqual(
    dev.selection,
    modules.map((m) => m.path),
  );
  assert.equal(dev.seen.filter((c) => c === 'RESTART').length, 1);
});

test('a module the library has no build of stops the run with its name; the device stays as the flash left it', async () => {
  const { dev, session, modules, deps } = await rig(['digikit/remote']);
  const r = await setupAfterFlash({
    session,
    device: 'dt2',
    ids: ['digikit/debug', 'digikit/remote'],
    modules,
    deps,
    reader: headers,
  });
  expect(r).toMatchObject({ ok: false, step: 'defaults' });
  if (!r.ok) assert.match(r.message, /digikit\/debug/);
  assert.deepEqual(dev.selection, [], 'nothing was selected');
  assert.equal(dev.seen.filter((c) => c === 'RESTART').length, 0, 'nothing restarted');
});

test('a service refresh that fails does not stop the defaults, as in the workbench; the result names the step and says the defaults ran', async () => {
  const ids = ['digikit/debug'];
  const { dev, session, modules, deps } = await rig(ids);
  const put = session.put.bind(session);
  let refused = false; // the refresh is the first service write; the install's own writes go through
  session.put = async (path, ...rest) => {
    if (path.startsWith('services/') && !refused) {
      refused = true;
      throw new Error('the card is full');
    }
    return put(path, ...rest);
  };
  const r = await setupAfterFlash({ session, device: 'dt2', ids, modules, deps, reader: headers });
  expect(r).toMatchObject({ ok: false, step: 'services' });
  if (!r.ok) assert.match(r.message, /card is full.*installed and the device restarted anyway/);
  assert.deepEqual(
    dev.selection,
    modules.map((m) => m.path),
  );
  assert.equal(dev.seen.filter((c) => c === 'RESTART').length, 1);
});
