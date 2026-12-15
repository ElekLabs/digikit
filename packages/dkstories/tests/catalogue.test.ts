import { describe, expect, it } from 'vitest';
import { catalogue } from '../preview/catalogue.ts';
// @ts-expect-error plain module of the server, no types
import { classify } from '../cli/components.mjs';

const story = (name: string, section: string, component: string) => ({ name, section, component });

describe('catalogue', () => {
  it('orders the sections, groups by component and puts the contract story first', () => {
    const sections = catalogue(
      [
        story('slot-ready', 'widgets', 'slot'),
        story('title-bar-long', 'components', 'title_bar'),
        story('slot-contract', 'widgets', 'slot'),
        story('slot-empty', 'widgets', 'slot'),
        story('glyph-knob', 'glyphs', 'glyphs'),
      ],
      ['glyphs', 'text', 'widgets', 'components'],
    );
    expect(sections.map((s) => s.id)).toEqual(['glyphs', 'text', 'widgets', 'components']);
    expect(sections[1]!.groups).toEqual([]);
    expect(sections[2]!.groups[0]!.stories.map((s) => s.name)).toEqual(['slot-contract', 'slot-ready', 'slot-empty']);
  });

  it('keeps a section nobody listed after the listed ones', () => {
    expect(catalogue([story('x-a', 'other', 'x')], ['glyphs']).map((s) => s.id)).toEqual(['glyphs', 'other']);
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
    expect(classify('slotted-a', 'sdk/stories/widgets/all.c', components)).toEqual({
      section: 'widgets',
      component: 'all',
    });
  });
  it('falls back to the source file', () => {
    expect(classify('glyph-knob', 'sdk/stories/glyphs.c', components)).toEqual({
      section: 'glyphs',
      component: 'glyphs',
    });
  });
});
