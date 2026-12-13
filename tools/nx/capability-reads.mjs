// The capabilities a TypeScript source reads (`capabilities: [..]` of a runtimeAcceptance record, docs/TESTING.md "Capabilities in selection"):
// the names read as `<x>.capabilities.<name>` or `<x>.capabilities?.<name>` (the typed reader of the device data, `deviceProfile(device).capabilities`),
// and the places that read the table in a form no name can be told from (`const { card } = x.capabilities`, `x.capabilities[name]`, `x.capabilities` passed on).
const READ = /\.capabilities\??\.(\w+)/g;
const OPAQUE = /\.capabilities\b(?!\??\.\w|\s*[(:])|\bcapabilities\??\[/g;

/** `{ names: Set, opaque: [text of the place] }` of one source text. */
export const capabilityReads = (text) => ({
  names: new Set([...text.matchAll(READ)].map((m) => m[1])),
  opaque: [...text.matchAll(OPAQUE)].map((m) => text.slice(Math.max(0, m.index - 20), m.index + 30).replace(/\s+/g, ' ')),
});
