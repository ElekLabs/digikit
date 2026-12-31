// What the report views derive from a result, and the player that they share.
import { expect, test, vi } from 'vitest';
import { metaText, testFiles, type Report, type TestResult } from '../ui/dsp-report/result.ts';
import { createSoundPlayer, type Audio } from '../ui/dsp-report/sound-player.ts';

const result = (of: string, name: string, status: TestResult['status']): TestResult => ({
  test: of,
  name,
  device: 'dn2',
  status,
  notes: [],
});

test('the cases of a test are one count of passes and a row for each other case', () => {
  const files = testFiles([
    result('Shift', 'a', 'pass'),
    result('Shift', 'b', 'fail'),
    result('Mix', 'c', 'pass'),
    result('Shift', 'd', 'pass'),
    result('Shift', 'e', 'notRun'),
  ]);
  expect(files.map((file) => [file.test, file.passed, file.others.map((other) => other.name)])).toEqual([
    ['Shift', 2, ['b', 'e']],
    ['Mix', 1, []],
  ]);
});

test('a check that a passed case did not run has its own row', () => {
  const note = 'Not run, the voice of this device cannot report its end: voice-ends.';
  const [file] = testFiles([{ ...result('Pluck', 'a', 'pass'), notes: [note] }]);
  expect(file!.passed).toBe(1);
  expect(file!.others.map(({ name, status, notes }) => [name, status, notes])).toEqual([['a', 'notRun', [note]]]);
});

test('the line of a run names version, date and devices, and only a full run says so', () => {
  const report = { version: '0.1.1', dateMs: new Date(2026, 11, 30, 20, 0).getTime(), devices: ['dn2'], quick: true };
  const name = () => 'Digitone II';
  expect(metaText(report as Report, name)).toBe('Version 0.1.1 · 30 Dec 2026, 20:00 · Digitone II');
  expect(metaText({ ...report, version: '', quick: false } as Report, name)).toBe(
    '30 Dec 2026, 20:00 · Digitone II · Full run',
  );
});

function players() {
  const made: (Audio & { url: string; paused: boolean; fail(): void })[] = [];
  const released: string[] = [];
  const player = createSoundPlayer(
    (src) => ({ url: `blob:${src}`, release: () => released.push(src) }),
    (url) => {
      let fail = () => {};
      const audio = {
        url,
        paused: false,
        currentTime: 0,
        ontimeupdate: null,
        onended: null,
        play: () => new Promise<void>((_, reject) => (fail = () => reject(new Error('no')))),
        pause() {
          audio.paused = true;
        },
        fail: () => fail(),
      };
      made.push(audio);
      return audio;
    },
  );
  return { player, made, released };
}
const source = { label: 'Source', src: 's' };
const output = { label: 'Output', src: 'o' };

test('one sound plays at a time, and a second press stops it', () => {
  const { player, made, released } = players();
  player.toggle(source);
  player.toggle(output);
  expect(made.map((audio) => audio.paused)).toEqual([true, false]);
  expect(released).toEqual(['s']);
  made[1]!.currentTime = 0.25;
  made[1]!.ontimeupdate?.(new Event('timeupdate'));
  expect(player.playing()).toEqual({ sound: output, seconds: 0.25 });
  player.toggle(output);
  expect(player.playing()).toBeUndefined();
  expect(released).toEqual(['s', 'o']);
});

test('a sound that ends or goes out of view is released', () => {
  const { player, made, released } = players();
  player.toggle(source);
  made[0]!.onended?.(new Event('ended'));
  expect(player.playing()).toBeUndefined();
  player.toggle(output);
  player.stopAny([source]);
  expect(player.playing()?.sound).toBe(output);
  player.stopAny([output]);
  expect(released).toEqual(['s', 'o']);
});

test('a sound that cannot play is named; one that was stopped is not', async () => {
  const { player, made } = players();
  player.toggle(source);
  player.toggle(output);
  made[0]!.fail();
  await vi.waitFor(() => expect(player.playing()?.sound).toBe(output));
  expect(player.failed()).toBeUndefined();
  made[1]!.fail();
  await vi.waitFor(() => expect(player.failed()).toBe(output));
  expect(player.playing()).toBeUndefined();
});
