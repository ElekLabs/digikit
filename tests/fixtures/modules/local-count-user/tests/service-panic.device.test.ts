import path from 'node:path';
import { decodeFault, readSettingsRecord, settingsValue } from '@digi/dk-session';
import { expect, test } from 'vitest';
import { CARD_SYMBOLS } from '@digi/regression/runtime/card-symbols.ts';
import { cardRigs } from '@digi/regression/runtime/card-rig.ts';
import { pausedProtocol } from '@digi/regression/runtime/debug-kit.ts';
import { crashInfo } from '@digi/regression/runtime/guest-mailbox.ts';
import { moduleArtifact } from '@digi/regression/runtime/module-artifact.ts';
import { packModuleVariant } from '@digi/regression/runtime/module-variant.ts';
import { RT } from '@digi/regression/runtime/runtime-roots.ts';
import { derivedModule } from '@digi/regression/runtime/service-files.ts';

/**
 * A panic in a service file: the fixture `test/local-count` fails a bounds check on the key 0xdeadbeef (`POISON_KEY`), which a variant of its
 * client emits while it loads. Only the device shows what such a panic leaves: the service's handler reaches the runtime's panic through
 * `dkc_panic`, the device resets, and the next boot is safe mode with the panic record.
 */
cardRigs('service panic', { dsp: 'zero', devices: ['dt2'], faults: true, roots: RT, symbols: CARD_SYMBOLS }, (h) => {
  test('a failed bounds check in a service leaves a panic record of the runtime, and the next boot is safe mode', async () => {
    const variant = await packModuleVariant({
      moduleDir: 'tests/fixtures/modules/local-count-user',
      id: 'test/local-count-user',
      device: 'dt2',
      edits: [{ file: 'src/module.c', from: '#define KEYS DK_KEY_A, DK_KEY_B, DK_KEY_C', to: '#define KEYS 0xdeadbeefu' }],
      out: path.join(h.artifacts, 'local-count-poison.dkm'),
    });
    // the variant keeps the needs of the packed client, so the card gets the service file with it
    const client = derivedModule(moduleArtifact(h.device, 'test/local-count-user'), variant);
    const user = { name: h.mod('test/local-count-user', 'user').name, file: client };

    await h.boot(await h.card({ modules: [user], selection: [user.name] }));
    const info = await h.ready(true);
    expect(info, 'the boot after the panic is safe mode').toMatchObject({ safe: 1, loaded: 0 });
    expect((await crashInfo(h.session, h.plan)).panic, 'the boot found a panic record').toBe(1);
    const record = await pausedProtocol(h.runtime, (dk) => readSettingsRecord(dk));
    const fault = decodeFault(settingsValue(record, 'dk/fault') ?? new Uint8Array());
    expect(fault, 'dk/fault names the panic').toMatchObject({ kind: 'panic', module: 'runtime', at: 0 });
    // the boot that found the record keeps it on the card as the settings key dk/fault: a store write on purpose
    h.allowStoreWrites(await h.storeWrites());
  });
});
