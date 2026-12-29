import { expect, it } from 'vitest';
import { parameterGroups } from '../../src/firmware/explore/parameter-groups';

const of = (...pages: string[]) => pages.map((page, index) => ({ page, index }));

it.each([
  { when: 'short', pages: ['Amp', 'FX', 'Amp', 'FX', 'Amp'], groups: [[undefined, 5]] },
  {
    when: 'long',
    pages: ['Amp', 'FX', 'Amp', 'FX', 'Amp', 'FX'],
    groups: [
      ['Amp', 3],
      ['FX', 3],
    ],
  },
])('a $when list', ({ pages, groups }) => {
  expect(parameterGroups(of(...pages)).map((group) => [group.page, group.parameters.length])).toEqual(groups);
});
