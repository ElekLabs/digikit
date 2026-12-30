// The files whose change TIA never narrows (docs/plans/test-impact-analysis.md "Decisions"): they alter behaviour with no line a device test
// ran (data, generated tables), reach every user (headers), or run only before the snapshot the coverage map starts from (boot code).
const CLASSES: [string, RegExp][] = [
  ['header', /\.(h|hpp|inc)$/],
  [
    'data',
    /^(ports|devices|sdk\/decl|sdk\/include|runtime\/core\/abi|runtime\/core\/include|packages\/runtime-abi)(\/|\.|$)/,
  ],
  ['data', /^runtime\/core\/abi\.toml$/],
  ['generated', /(^|\/)(generated|gen)\/|\.generated\.|\.gen\.[a-z]+$/],
  ['boot', /^runtime\/core\/(link|lifecycle)\/|(^|\/)(boot|start|crt0|entry)[^/]*\.(c|rs|s|S|ld)$/],
];

/** The class name of `path` (header, data, generated, boot), or undefined when TIA may narrow by it. */
export const wideClassOf = (path: string | undefined): string | undefined =>
  path ? CLASSES.find(([, re]) => re.test(path))?.[0] : undefined;
