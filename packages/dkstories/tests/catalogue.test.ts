import { describe, expect, it } from 'vitest';
import { catalogue } from '../preview/catalogue.ts';
// @ts-expect-error plain module of the server, no types
import { classify } from '../cli/components.mjs';

const story = (name: string, section: string, component: string, more: object = {}) => ({
  name,
  section,
  component,
  ...more,
});

describe('catalogue', () => {
  it('orders the sections and lists the showcase first, the contract story first among the edge cases', () => {
    const sections = catalogue(
      [
        story('slot-ready', 'widgets', 'slot'),
        story('title-bar-long', 'components', 'title_bar'),
        story('slot-contract', 'widgets', 'slot', { contract: 'slot' }),
        story('slot-showcase', 'widgets', 'slot', { showcase: true }),
        story('slot-empty', 'widgets', 'slot'),
      ],
      ['foundation', 'widgets', 'components'],
    );
    expect(sections.map((s) => s.id)).toEqual(['foundation', 'widgets', 'components']);
    expect(sections[0]!.groups).toEqual([]);
    const slot = sections[1]!.groups[0]!;
    expect(slot.first.map((s) => s.name)).toEqual(['slot-showcase']);
    expect(slot.edge.map((s) => s.name)).toEqual(['slot-contract', 'slot-ready', 'slot-empty']);
  });

  it('lists the stories of a component without a showcase as they come, with no edge cases', () => {
    const [text] = catalogue(
      [story('text-small', 'foundation', 'text'), story('text-large', 'foundation', 'text')],
      ['foundation'],
    );
    expect(text!.groups[0]!.first.map((s) => s.name)).toEqual(['text-small', 'text-large']);
    expect(text!.groups[0]!.edge).toEqual([]);
  });

  it('keeps a section nobody listed after the listed ones', () => {
    expect(catalogue([story('x-a', 'other', 'x')], ['foundation']).map((s) => s.id)).toEqual(['foundation', 'other']);
  });
});

describe('classify', () => {
  const components = new Map([
    ['value', { tier: 'components' }],
    ['value_bar', { tier: 'components' }],
    ['slot', { tier: 'widgets' }],
  ]);
  it('takes the longest component whose name starts the story name', () => {
    expect(classify('value-bar-half', 'sdk/stories/components/value_bar.c', components)).toEqual({
      section: 'components',
      component: 'value_bar',
    });
    expect(classify('slot', 'x.c', components).component).toBe('slot');
  });
  it('does not match a name that merely begins with the letters', () => {
    expect(classify('slotted-a', 'sdk/stories/widgets/other.c', components)).toEqual({
      section: 'widgets',
      component: 'other',
    });
  });
  it('falls back to the source file; the text specimens are Foundation', () => {
    expect(classify('text-small', 'sdk/stories/text.c', components)).toEqual({
      section: 'foundation',
      component: 'text',
    });
  });
  it('places a page of the Contexts gallery by its name', () => {
    expect(classify('contexts-settings-row-2', '', components)).toEqual({
      section: 'contexts',
      component: 'settings-row',
    });
  });
});
