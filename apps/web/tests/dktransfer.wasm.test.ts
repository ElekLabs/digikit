// The merged module list of the Transfer page (`mergeView`, `libraryModule`, `headerInfo` in dktransfer.ts) with the real fit rule of patchkit.wasm: what fits,
// the warnings with their texts, the load failures. The rest of the Transfer logic runs in dktransfer.test.ts with a fit stand-in.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { readFileSync } from 'node:fs';
import { TABLE_VERSION, fileHashHex, poolHash, type ModuleState } from '@digi/dk-session';
import { checkCardFile } from '@digi/workbench-core/library/compatibility.ts';
import { DkNeeds } from '@digi/workbench-core/modules/dkneeds.ts';
import { headerInfo, libraryModule, mergeView } from '@digi/workbench-core/modules/dktransfer.ts';
import { dkm, needsOf } from './support/dkm.ts';
import { WASM, useFitWasm } from './fit-wasm.ts';

await useFitWasm();
/** The real header decoder of the wasm: it reads the files of `dkm()`. */
const reader = await DkNeeds.create(new Uint8Array(readFileSync(WASM)));

test('header, library module, the merged list (the real fit rule)', async () => {
  const mach = dkm('someone/machine', { machine: 1, dsp: 64, size: 900 });
  const sine = dkm('test/sine', { machine: 1, dsp: 400, size: 800 });
  const tool = dkm('someone/tool', { size: 500 });
  assert.deepEqual([headerInfo(reader, mach)?.group, headerInfo(reader, mach)?.version], ['Machines', '0.1.2']);
  assert.equal(headerInfo(reader, dkm('a', { fx: 1 }))?.group, 'Effects');
  assert.equal(headerInfo(reader, tool)?.group, 'Tools');
  assert.equal(headerInfo(reader, new Uint8Array(300)), null);
  assert.equal(await libraryModule(reader, new Uint8Array(300)), null);
  const lm = (await libraryModule(reader, mach, needsOf))!;
  assert.deepEqual(
    [lm.id, lm.label, lm.test, lm.path, lm.file_size, lm.hash],
    ['someone/machine', 'machine', false, 'modules/machine/someone-machine.dkm', 900, fileHashHex(mach)],
  );
  assert.deepEqual([lm.needs?.ARENA, lm.needs?.DSP_AREA, lm.needs?.file_size], [120, 64, 900]);
  // no reader, or a file the reader says the loader would refuse: no needs, so no fit verdict (the device still refuses what does not load)
  assert.equal((await libraryModule(reader, mach))?.needs, null);
  assert.equal((await libraryModule(reader, mach, () => null))?.needs, null);
  const unknown = mergeView(
    reader,
    [(await libraryModule(reader, mach, () => null))!],
    [],
    [],
    [{ owner: poolHash('core'), name: poolHash('modules'), limit: 8, used: 8, largest: 0, limitKind: 0 }],
    {},
  );
  assert.deepEqual([unknown.modules[0].warnings, unknown.modules[0].needs], [[], undefined]);

  const library = [(await libraryModule(reader, sine, needsOf))!, lm, (await libraryModule(reader, tool, needsOf))!];
  const card = [
    { path: 'modules/machine/someone-machine.dkm', size: 900, hash: fileHashHex(mach) }, // same file
    { path: 'modules/tool/someone-tool.dkm', size: 500, hash: 'ff' }, // same path, other bytes
    { path: 'modules/other.dkm', size: 700, hash: 'aa' }, // not from the library
    { path: 'modules/junk.dkm', size: 9, hash: 'bb' },
  ];
  const headers = {
    'modules/machine/someone-machine.dkm': { head: mach },
    'modules/tool/someone-tool.dkm': { head: tool },
    'modules/other.dkm': { head: dkm('someone/effect', { fx: 1, size: 700 }) },
    'modules/junk.dkm': { head: new Uint8Array(0), failed: true as const },
  };
  // the device has 1000 bytes of DSP area, 50 of them in one free piece (a loaded module sits in the rest)
  const pool = (id: string, limit: number, used: number, largest: number) => ({
    owner: poolHash(id.split('.')[0]),
    name: poolHash(id.split('.')[1]),
    limit,
    used,
    largest,
    limitKind: 2,
  });
  const cap = [pool('core.modules', 8, 1, 0), pool('core.arena', 1000, 0, 300), pool('core.dsp_area', 1000, 0, 50)];
  const v = mergeView(reader, library, card, ['someone/machine', 'someone/effect'], cap, headers);
  assert.deepEqual(
    v.modules.map((r) => r.id),
    ['someone/machine', 'test/sine', 'someone/tool'],
  ); // group, test last, id
  const by = Object.fromEntries(v.modules.map((r) => [r.id, r]));
  assert.deepEqual(
    [by['someone/machine'].on_card, by['someone/machine'].loaded, by['someone/machine'].fits],
    ['yes', true, true],
  );
  assert.equal(by['someone/tool'].on_card, 'other version');
  assert.deepEqual([by['test/sine'].on_card, by['test/sine'].fits, by['test/sine'].test], ['no', false, true]); // DSP 400 > largest 50
  assert.match(
    by['test/sine'].warnings[0],
    /DSP memory 350 bytes short; fits when the modules loaded now are not selected/,
  );
  // a file the last boot selected and the loader refused says why; a loaded one and an unrelated one do not
  const failed: ModuleState[] = [
    { index: 0, name: 'someone-tool.dkm', state: 'FAILED', result: -7, detail: [0, 0], needs: 'usb-bulk' },
  ];
  const why = mergeView(reader, library, card, ['someone/machine', 'someone/effect'], cap, headers, failed);
  assert.equal(
    why.modules.find((r) => r.id === 'someone/tool')!.not_loaded,
    'someone-tool not loaded: this firmware has no core/usb-bulk. Flash firmware from the Firmware page.',
  );
  assert.equal(why.modules.filter((r) => r.not_loaded).length, 1);
  assert.equal(
    mergeView(reader, library, card, ['someone/tool'], cap, headers, failed).modules.find(
      (r) => r.id === 'someone/tool',
    )!.not_loaded,
    undefined,
  );
  // more than the device has at all: no way out by deselecting
  const huge = (await libraryModule(reader, dkm('test/huge', { machine: 1, dsp: 2000, size: 800 }), needsOf))!;
  assert.match(
    mergeView(reader, [huge], [], [], cap, {}).modules[0].warnings![0],
    /DSP memory .* short; more than this device has/,
  );
  // a capacity without a pool (an older runtime) does not judge it
  assert.equal(mergeView(reader, library, [], [], [cap[0]], {}).modules[1].fits, true);
  const extra = Object.fromEntries(v.card_only.map((r) => [r.card_path!, r]));
  assert.deepEqual(
    [extra['modules/other.dkm'].group, extra['modules/other.dkm'].loaded, extra['modules/other.dkm'].name],
    ['Effects', true, 'someone/effect'],
  );
  assert.deepEqual([extra['modules/junk.dkm'].known, extra['modules/junk.dkm'].group], [false, null]);
  assert.equal(mergeView(reader, library, [], [], null, {}).modules[0].fits, null); // no CAPACITY: no verdict
});

test('header table: only TABLE_VERSION is read, a service is grouped as Services, every other version is an older runtime', () => {
  assert.equal(headerInfo(reader, dkm('x/m', { machine: 1 }))?.group, 'Machines');
  assert.equal(headerInfo(reader, dkm('x/s', { role: 1 }))?.group, 'Services');
  assert.equal(headerInfo(reader, dkm('x/s', { machine: 1, role: 1 }))?.group, 'Services');
  assert.equal(headerInfo(reader, dkm('x/l', { lfo: 1 }))?.group, 'LFO shapes');
  assert.equal(headerInfo(reader, dkm('x/t'))?.group, 'Tools');
  assert.equal(checkCardFile(reader, dkm('x/m', { machine: 1 })).kind, 'ok');
  // the versions 1 to 3 of the packers before version 4 are refused as the others are
  for (const tableVersion of [0, 1, 2, 3, TABLE_VERSION + 1]) {
    const f = dkm('x/o', { machine: 1, role: 1, tableVersion });
    assert.equal(checkCardFile(reader, f).kind, 'refused', `version ${tableVersion}`);
    assert.equal(headerInfo(reader, f)?.group, null, `version ${tableVersion}`);
  }
});
