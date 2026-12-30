import { describe, expect, it } from 'vitest';
import { optionsFromArgs } from '../command-line.ts';

describe('the command line of module:new', () => {
  it('keeps every value as the text that was typed', () => {
    expect(optionsFromArgs(['tool', 'alice/hello', '--short', '007', '--title=909', '--dir', '12'])).toEqual({
      kind: 'tool',
      id: 'alice/hello',
      short: '007',
      title: '909',
      dir: '12',
      build: true,
    });
  });

  it('reads --no-build', () => {
    expect(optionsFromArgs(['service', 'midi', '--no-build'])).toEqual({ kind: 'service', id: 'midi', build: false });
  });

  it.each([[['widget', 'alice/x']], [['fx']], [['fx', 'alice/x', 'extra']], [['fx', 'alice/x', '--colour', 'red']]])(
    'refuses %j',
    (args) => {
      expect(() => optionsFromArgs(args)).toThrow();
    },
  );
});
