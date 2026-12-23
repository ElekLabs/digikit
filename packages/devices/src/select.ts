// The device selector of a test record: `{ where: 'capabilities.dsp', is: 'sharc' }` or `{ where: 'patch_sets.emulator', contains: 'core/health' }`,
// evaluated over parsed device files. Pure: the caller reads and parses `devices/*.toml`.
export type Doc = Record<string, unknown>;
export type DeviceSelector = { where?: unknown; is?: unknown; contains?: unknown };

const valueAt = (doc: Doc, path: string): unknown =>
  path.split('.').reduce<unknown>((v, k) => (v as Record<string, unknown> | undefined)?.[k], doc);

/**
 * The short ids of the devices whose value at the dotted `path` (`capabilities.dsp`) matches: `is` (a string equal to the value) or `contains` (a
 * string that is an element of the list value, as `patch_sets.emulator` holds `core/health`). Exactly one of the two, a string; `where` must be a
 * string and exist in at least one document, and at least one device must match: an error names the selector and `owner` (the record's file).
 * Documents without `device.short` are no devices.
 */
export const selectDevices = (docs: readonly Doc[], selector: DeviceSelector, owner: string): string[] => {
  const { where: path, is, contains } = selector;
  const text = JSON.stringify(selector);
  if (typeof path !== 'string') throw new Error(`${owner}: selector ${text} needs a string \`where\``);
  if (is === undefined && contains === undefined)
    throw new Error(`${owner}: selector ${text} needs a string \`is\` or \`contains\``);
  if (is !== undefined && contains !== undefined)
    throw new Error(`${owner}: selector ${text} names both \`is\` and \`contains\`: use one`);
  const form = is !== undefined ? 'is' : 'contains';
  if (typeof (is ?? contains) !== 'string') throw new Error(`${owner}: selector ${text} needs a string \`${form}\``);
  const all = docs.filter((d) => valueAt(d, 'device.short'));
  if (!all.some((d) => valueAt(d, path) !== undefined))
    throw new Error(`${owner}: selector ${text} names a path that no devices/*.toml has`);
  const matches = (value: unknown) =>
    is !== undefined ? value === is : Array.isArray(value) && value.includes(contains);
  const hit = all.filter((d) => matches(valueAt(d, path))).map((d) => String(valueAt(d, 'device.short')));
  if (!hit.length) throw new Error(`${owner}: selector ${text} matches no device`);
  return hit;
};
