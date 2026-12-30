import { describe, expect, it } from 'vitest';
import { partialStagingMessage } from '../partial-staging.mjs';
import { checkedByCi } from '../rust-files.mjs';

const manifests = {
  'packages/patchkit': '[package]\nname = "patchkit"\nedition = "2021"\n',
  'ports/bindings/rs': '[package]\nname = "dkfw"\n',
  'runtime/core/src/rs': '[package]\nname = "dkrt"\n',
  'tools/other': '[package]\nname = "not-listed"\n',
};
const read = (d) => manifests[d] ?? null;

describe('Rust files CI checks', () => {
  it('covers a crate of the list and the runtime crate, with nested modules', () => {
    expect(checkedByCi('packages/patchkit/src/a/b.rs', read)).toBe(true);
    expect(checkedByCi('runtime/core/src/rs/lib.rs', read)).toBe(true);
  });
  it('leaves dkfw and crates outside the list alone', () => {
    expect(checkedByCi('ports/bindings/rs/src/lib.rs', read)).toBe(false);
    expect(checkedByCi('tools/other/src/x.rs', read)).toBe(false);
    expect(checkedByCi('loose/file.rs', read)).toBe(false);
  });
});

describe('partially staged files', () => {
  it('names each file whose working tree differs from the index', () => {
    const msg = partialStagingMessage(['a.ts', 'b.ts'], (f) => f === 'b.ts');
    expect(msg).toContain('b.ts is partially staged');
    expect(msg).not.toContain('a.ts');
  });
  it('passes when every file is fully staged', () => {
    expect(partialStagingMessage(['a.ts'], () => false)).toBeNull();
  });
});
