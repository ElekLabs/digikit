import type { StoryEntry } from './story-manifest.ts';

/** The stories one header's page shows: the examples in page order (the first is the example at the top) and the test picture. */
export interface HeaderStories {
  contract: StoryEntry | undefined;
  examples: StoryEntry[];
}

/**
 * The name rule that gives a page its stories. A component header (`dk/ui/<tier>/<name>.h`) takes the stories of its component. A header with no
 * component stories takes the scenario stories of the story file with its name (`chooser.c` for `chooser.h` and `chooser_view.h`), and stories
 * whose name starts with `<folder>-<name>-` (`sample-picker-` for `dk/sample/picker.h`). A header with
 * none of these takes the scenario stories of the headers that its shared source includes (the sample picker is built on the chooser). The showcase
 * story is first; without one, a `-start` story is.
 */
export function storiesOfHeader(
  stories: readonly StoryEntry[],
  headerPath: string,
  sourceIncludes: readonly string[] = [],
): HeaderStories {
  const baseOf = (p: string) => p.replace(/\.h$/, '').split('/').at(-1) ?? '';
  const scenariosOf = (base: string) => (s: StoryEntry) =>
    s.section === 'scenarios' && (s.component === base || `${s.component}_view` === base);
  const parts = headerPath.replace(/\.h$/, '').split('/');
  const base = baseOf(headerPath);
  const folder = parts.at(-2) ?? '';
  let mine =
    parts.length === 4 && parts[1] === 'ui'
      ? stories.filter((s) => s.section === parts[2] && s.component === base)
      : [];
  if (mine.length === 0) {
    const prefix = `${folder}-${base}-`.replaceAll('_', '-');
    const own = scenariosOf(base);
    mine = stories.filter((s) => s.name.startsWith(prefix) || own(s));
  }
  if (mine.length === 0) mine = sourceIncludes.flatMap((p) => stories.filter(scenariosOf(baseOf(p))));
  const rest = mine.filter((s) => !s.contract);
  const rank = (s: StoryEntry) => (s.showcase ? 0 : s.name.endsWith('-start') ? 1 : 2);
  return { contract: mine.find((s) => s.contract), examples: rest.toSorted((a, b) => rank(a) - rank(b)) };
}
