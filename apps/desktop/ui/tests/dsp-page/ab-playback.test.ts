import { createSoundPlayer, type Audio } from '@digi/workbench-core/ui/dsp-report/sound-player.ts';
import { createSpeaker } from '@digi/workbench-core/ui/dsp-report/speaker.ts';
import { expect, test, vi } from 'vitest';
import { createAbPlayback, type AbSound } from '../../src/dsp-page/recording/ab-playback';

const sound = (): AbSound => ({
  play: vi.fn(async () => {}),
  pause: vi.fn(),
  load: vi.fn(),
  removeAttribute: vi.fn(),
  currentTime: 0,
  duration: 3,
});

test('the other side takes over the position and goes on playing', () => {
  const position = vi.fn();
  const playback = createAbPlayback(0, position, createSpeaker());
  const [a, b] = [sound(), sound()];
  playback.attach(0, a);
  playback.attach(1, b);
  playback.select(1);
  expect(playback.active()).toBe(0);
  playback.loaded(0, 3);
  playback.loaded(1, 3);
  playback.toggle();
  a.currentTime = 1.25;
  playback.select(1);
  expect(a.pause).toHaveBeenCalledOnce();
  expect(b.currentTime).toBe(1.25);
  expect(b.play).toHaveBeenCalledOnce();
  expect(position).toHaveBeenLastCalledWith(1.25);
  playback.release();
  expect(a.load).toHaveBeenCalledOnce();
  expect(b.load).toHaveBeenCalledOnce();
});

test('one sound at a time: a failure sound stops the take, and the take stops the failure sound', () => {
  const speaker = createSpeaker();
  const take = sound();
  const playback = createAbPlayback(0, () => {}, speaker);
  playback.attach(0, take);
  playback.loaded(0, 3);
  const failure: Audio = {
    play: async () => {},
    pause: vi.fn(),
    currentTime: 0,
    ontimeupdate: null,
    onended: null,
  };
  const player = createSoundPlayer(undefined, () => failure, speaker);

  playback.toggle();
  const output = { label: 'Output', src: 'data:,' };
  player.toggle(output);
  expect(take.pause).toHaveBeenCalledOnce();
  expect(playback.playing()).toBe(false);

  playback.toggle();
  expect(failure.pause).toHaveBeenCalledOnce();
  expect(player.playing()).toBeUndefined();

  // the dialog closes: only its own sound stops
  player.toggle(output);
  speaker.silence('takes');
  expect(player.playing()).toBeDefined();
});
