// What a refused live load says: the refusal detail word of the runtime's log, read back and put in words (src/modules/refusal-word.ts, src/transfer/refusal-text.ts).
import { nameHash, type DkLogEvent } from '@digi/dk-session';
import { LOG_KIND } from '@digi/dk-session/gen_proto';
import { expect, test } from 'vitest';
import { logMark, refusalWord } from '../src/modules/refusal-word.ts';
import { liveResult } from '../src/transfer/live-ops.ts';
import { refusalReason } from '../src/transfer/refusal-text.ts';

const word = (rule: number, pkg: number, arg: number) => ((rule << 24) | (pkg << 16) | arg) >>> 0;
const hashOf = (name: string, bits = 0xffff) => nameHash(name) & bits;
const NAMES = { services: ['machines', 'project', 'port'] };
const PATH = 'modules/machine/fadedlimes-analog.dkm';

/** A LIFECYCLE event of `file` ending (phase 1) its `check` (step 32) with `status` and `detail`. */
const lifecycle = (file: string, phase: number, status: number, detail: number, seq = 1): DkLogEvent => ({
  seq,
  time: seq,
  kind: LOG_KIND.LIFECYCLE,
  flags: 0,
  args: [2, nameHash(file), phase | (32 << 8) | (0xff << 24), status >>> 0, detail],
});

test('E_MISSING names the service the need rule is about', () => {
  const text = refusalReason(word(1, 2, hashOf('machines')), PATH, NAMES);
  expect(text).toBe('fadedlimes-analog needs machines: it is not loaded, and no file on the card provides it.');
  // a hash the workbench does not know is told by the hash, not guessed
  expect(refusalReason(word(1, 2, 0x1234), PATH, NAMES)).toContain('a service (hash 1234)');
});

test('E_PLAN_FIT names the short pool by owner.name and label', () => {
  const text = refusalReason(word(5, 0xff, 0x26aa), PATH, NAMES)!;
  expect(text).toContain('core.modules');
  expect(text).toContain('(module records)');
  expect(refusalReason(word(5, 0xff, 0xdead), PATH, NAMES)).toContain('a pool (hash dead) is short');
});

test('a service whose start failed with E_MISSING is told as such, and another status is told by its number', () => {
  expect(refusalReason(word(11, 0xff, 0xffb7), PATH, NAMES)).toContain('project service cannot read the project');
  expect(refusalReason(word(11, 0xff, 8), PATH, NAMES)).toBe('Refused (refused, status 8).');
});

test('-73 with no log detail is worded neutrally, and names no service', () => {
  const none = { done: [], refused: [{ path: PATH, result: -73 }], failed: [] };
  expect(liveResult('load', PATH, none).text).toMatch(/^Something the module needs is missing/);
  expect(liveResult('load', PATH, none).text).not.toMatch(/service the module needs is not loaded/);
  const named = {
    done: [],
    refused: [{ path: PATH, result: -73, refusal: word(1, 2, hashOf('machines')) }],
    failed: [],
  };
  expect(liveResult('load', PATH, named, [], NAMES).text).toContain('needs machines');
});

test('no detail word, or a zero word, gives no exact reason', () => {
  expect(refusalReason(undefined, PATH, NAMES)).toBeUndefined();
  expect(refusalReason(0, PATH, NAMES)).toBeUndefined();
});

test('refusalWord reads the latest refused step of the file from the log, and nothing when the log cannot be read', async () => {
  const w = word(1, 2, hashOf('machines'));
  const log = [
    lifecycle(PATH, 0, 0, 0, 1),
    lifecycle('modules/other.dkm', 1, -73, word(8, 0, 0), 2),
    lifecycle(PATH, 1, -73, w, 3),
  ];
  expect(await refusalWord({ readLog: async () => log }, PATH)).toBe(w);
  expect(await refusalWord({ readLog: async () => [lifecycle(PATH, 1, 0, 0x1000, 1)] }, PATH)).toBeUndefined();
  expect(
    await refusalWord(
      {
        readLog: async () => {
          throw new Error('no debug module');
        },
      },
      PATH,
    ),
  ).toBeUndefined();
});

test('a refusal that is older than the mark is not shown for a new failure', async () => {
  const old = word(1, 2, hashOf('machines'));
  const log = [lifecycle(PATH, 1, -73, old, 3)];
  const mark = await logMark({ readLog: async () => log });
  expect(mark).toBe(3);
  // the new change was refused without a detail: the old word must not stand in for it
  expect(await refusalWord({ readLog: async () => log }, PATH, mark)).toBeUndefined();
  const fresh = word(5, 0xff, 0x26aa);
  expect(await refusalWord({ readLog: async () => [...log, lifecycle(PATH, 1, -78, fresh, 4)] }, PATH, mark)).toBe(
    fresh,
  );
  expect(await logMark({ readLog: async () => [] })).toBe(-1);
});

test('a live Load result says the exact reason per code, and the plain sentence of the code without a detail', () => {
  const none = { done: [], refused: [], failed: [] };
  const missing = liveResult(
    'load',
    PATH,
    { ...none, refused: [{ path: PATH, result: -73, refusal: word(1, 2, hashOf('machines')) }] },
    [],
    NAMES,
  );
  expect(missing.text).toContain('needs machines');
  expect(missing.needsBoot).toBe(true);
  const boot = liveResult('load', PATH, { ...none, refused: [{ path: PATH, result: -45 }] });
  expect(boot.text).toContain('only the boot can start');
  expect(boot.text).not.toContain('(a service starts at boot)');
  const fit = liveResult(
    'load',
    PATH,
    { ...none, refused: [{ path: PATH, result: -78, refusal: word(5, 0xff, 0x26aa) }] },
    [],
    NAMES,
  );
  expect(fit.text).toContain('core.modules');
  expect(fit.text.endsWith('Nothing changed.')).toBe(true);
});
