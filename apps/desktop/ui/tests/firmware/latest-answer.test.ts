import { describe, expect, it } from 'vitest';
import { LatestAnswer } from '../../src/firmware/explore/latest-answer';

describe('LatestAnswer', () => {
  // answers to two questions, in the order they arrive: which of them are taken
  it.each([
    { order: [0, 1], taken: [true, true] },
    { order: [1, 0], taken: [true, false] },
  ])('takes answers that arrive as $order: $taken', ({ order, taken }) => {
    const latest = new LatestAnswer();
    const questions = [latest.ask(), latest.ask()];
    expect(order.map((index) => questions[index]!.accept())).toEqual(taken);
  });

  it.each([
    { after: 'nothing', act: () => {}, expected: true },
    { after: 'another question', act: (latest: LatestAnswer) => void latest.ask(), expected: false },
    { after: 'a drop', act: (latest: LatestAnswer) => latest.drop(), expected: false },
  ])('a question is still the latest after $after: $expected', ({ act, expected }) => {
    const latest = new LatestAnswer();
    const question = latest.ask();
    act(latest);
    expect(question.isLatest()).toBe(expected);
  });
});
