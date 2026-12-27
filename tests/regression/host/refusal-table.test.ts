import { LOAD_STATUS } from '@digi/dk-session/gen_proto';
import { expect, test } from 'vitest';
import { ROWS, type Proof } from '../../../runtime/core/tests/refusal/refusal-table.ts';

// That each proof names a test that exists is checked by tools/lint/refusal-proofs.mjs (`workspace:test-contract`).
const names = LOAD_STATUS.map(([, name]) => name);

test('every load status has a row, and every row names a load status', () => {
  expect(Object.keys(ROWS).toSorted()).toEqual([...names].toSorted());
});

test('a row without a proof says why', () => {
  const short = Object.entries(ROWS).filter(([, r]) => !('fail' in r) && r.reason.length <= 10);
  expect(short.map(([code]) => code)).toEqual([]);
});

test('a module-file fixture is never marked reserved or not-a-load for a code a file can cause', () => {
  // the codes the loader and the boot plan give a module of the selection: each has a fixture or is listed as open
  const fileCodes = [
    'E_NOT_FOUND',
    'E_SHA',
    'E_FORMAT',
    'E_IMPORT',
    'E_NOMEM',
    'E_LOADED',
    'E_TOO_BIG',
    'E_DECL_ID',
    'E_DECL_USES',
    'E_PLAN_KIND',
    'E_PLAN_KEY',
    'E_PLAN_FIT',
    'E_INIT',
    'E_DECL_KIND',
    'E_CONTRACT',
    'E_MISSING',
    'E_SVC_ABI',
    'E_DSP_NOSPACE',
    'E_DSP_ROWS',
    'E_SAFE_MODE',
  ];
  for (const code of fileCodes)
    expect('fail' in ROWS[code]!, `${code} has a must-fail and a must-pass fixture`).toBe(true);
});

test('the open rows are the known gaps', () => {
  const open = Object.entries(ROWS)
    .filter(([, r]) => 'kind' in r && r.kind === 'open')
    .map(([c]) => c);
  // a gap that gets a fixture leaves this list; a new gap is a decision, not an accident
  expect(open.toSorted()).toEqual(
    [
      'E_BOOT_ONLY',
      'E_CARD_BUSY',
      'E_DSP_IMPORT',
      'E_NO_REGISTRY',
      'E_READ',
      'E_REG_DEVICE',
      'E_SEL_WRITE',
      'E_TABLE',
    ].toSorted(),
  );
});

test('a proof names a test of its own file, not the table', () => {
  const proofs: Proof[] = Object.values(ROWS).flatMap((r) => ('fail' in r ? [r.fail, r.pass] : (r.covered ?? [])));
  for (const p of proofs) expect(p.file).not.toContain('refusal-table');
});
