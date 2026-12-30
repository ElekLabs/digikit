// The result line of a transfer run that did not fail: the counts of files sent and skipped, the end text of the bar, a stopped run's counts.
import assert from 'node:assert/strict';
import { test } from 'vitest';
import { runSummary } from '../src/transfer/run-summary.ts';

test('a transfer run counts the files sent and skipped', () => {
  const lines = [
    'Installing a, b on the device',
    'Uploading modules/a.dkm (2048 bytes)',
    'b: already on the card, not uploaded',
  ];
  const ok = runSummary({ what: 'Installing', target: 'the emulator', message: 'On the card.', lines });
  assert.equal(ok.text, 'installed on the emulator · sent 1, skipped 1 · On the card.');
  assert.equal(ok.detail, lines.join('\n'));
  // a sample upload run: counts come from the file lines, "verified" only when every file is
  const sent = runSummary({
    what: 'Uploading',
    target: 'Emulator',
    lines: ['a: verified', 'b: verified', 'c: verified'],
  });
  assert.deepEqual([sent.level, sent.text], ['info', 'uploaded 3 files on Emulator, verified']);
  const none = runSummary({
    what: 'Uploading',
    target: 'Emulator',
    lines: ['a: not sent: the folder x could not be made'],
  });
  assert.deepEqual([none.level, none.text], ['error', 'uploaded 0 files on Emulator']);
  // a stopped run is an info line with its counts and the line of each file
  const stopped = runSummary({
    what: 'Uploading',
    target: 'Emulator',
    cancelled: '1 of 3 uploaded, 2 not sent',
    lines: ['a: verified', 'b: cancelled while sending', 'c: not sent: cancelled'],
  });
  assert.deepEqual([stopped.level, stopped.text], ['info', 'uploading cancelled: 1 of 3 uploaded, 2 not sent']);
  assert.match(stopped.detail ?? '', /b: cancelled while sending/);
});
