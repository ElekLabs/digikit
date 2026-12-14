// The PGO state of the running binary (apps/desktop/ui/src/emulator/pgo-warning.ts): each state, its text and its fix.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { PGO_COMMAND, pgoState, pgoWarning } from '../../src/emulator/pgo-warning.ts';

test('a matching profile is valid: no fix, no warning, the path shown', () => {
  const state = pgoState({ pgo: 'ok', pgo_detail: '', pgo_profile: '/out/current.profdata' });
  assert.equal(state.kind, 'ok');
  assert.equal(state.invalid, false);
  assert.equal(state.summary, 'Built with a profile that matches this build.');
  assert.equal(state.fix, '');
  assert.equal(state.profile, '/out/current.profdata');
  assert.equal(pgoWarning({ pgo: 'ok' }), undefined);
});

test('an unreported or unknown state is neither valid nor a warning', () => {
  for (const info of [undefined, {}, { pgo: null }, { pgo: 'something-new' }]) {
    const state = pgoState(info);
    assert.equal(state.kind, 'unknown');
    assert.equal(state.invalid, false);
    assert.equal(pgoWarning(info), undefined);
  }
});

test('a build without a profile says what it costs and gives the fix and the reason', () => {
  for (const pgo of ['stale', 'missing', 'failed', 'skipped']) {
    const state = pgoState({ pgo, pgo_detail: 'changed: sources', pgo_profile: '' });
    assert.equal(state.kind, 'missing');
    assert.equal(state.invalid, true);
    assert.equal(state.summary, 'Built without a profile: DSP runs about 30% slower.');
    assert.equal(state.reason, 'changed: sources.');
    assert.equal(state.fix, 'Run `mise run perf:pgo:both`, then relaunch.');
    assert.equal(state.command, PGO_COMMAND);
    assert.equal(state.profile, undefined);
  }
});

test('a mismatch has its own summary and keeps the profile path', () => {
  const state = pgoState({ pgo: 'mismatch', pgo_detail: '', pgo_profile: '/p.profdata' });
  assert.equal(state.kind, 'mismatch');
  assert.equal(state.summary, 'The profile does not match this build: DSP runs about 30% slower.');
  assert.equal(state.reason, '');
  assert.equal(state.profile, '/p.profdata');
});

test('the status bar warning is the summary, the reason and the fix', () => {
  const w = pgoWarning({ pgo: 'stale', pgo_detail: 'changed: sources' });
  assert.equal(w?.label, 'no PGO');
  assert.deepEqual(w?.title.split('\n'), [
    'Built without a profile: DSP runs about 30% slower.',
    'changed: sources.',
    'Run `mise run perf:pgo:both`, then relaunch.',
  ]);
  assert.equal(pgoWarning({ pgo: 'missing', pgo_detail: '' })?.title.split('\n').length, 2);
});
