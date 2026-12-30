// Rule `test-reach` of the layer check over small made-up trees.
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { BASELINE, checkTestReach, entryOf, grownEntries, testReaches } from '../layercheck/test-reach.mjs';

const dirs = [];
afterEach(() => {
  for (const d of dirs.splice(0)) rmSync(d, { recursive: true, force: true });
});

function tree(files) {
  const root = mkdtempSync(join(tmpdir(), 'test-reach-'));
  dirs.push(root);
  const projects = {
    'vitest.host/module-tests.json': '{ "name": "module-tests", "include": "services/**/tests/**/*.test.ts" }',
    'vitest.host/sharc-rig-kit-integration.json':
      '{ "name": "sharc-rig-kit-integration", "include": "services/**/tests/**/*.integration.test.ts" }',
  };
  for (const [name, text] of Object.entries({ ...projects, ...files })) {
    mkdirSync(dirname(join(root, name)), { recursive: true });
    writeFileSync(join(root, name), text);
  }
  return root;
}

const known = (name, more) => ({ name, cached: true, hasTests: () => true, artifacts: () => undefined, ...more });
const tables = [known('quick', { artifacts: () => 'binary(packed)' }), known('host'), known('lib', { lib: true })];
const crate = (name) => `[package]\nname = "${name}"\n`;

const reached = (files) => testReaches(tree(files), tables).map(entryOf);

describe('test-reach', () => {
  it('sees a sibling a C include climbs to', () => {
    expect(reached({ 'services/fx/tests/fake.c': '#include "../src/a.c"\n#include "../../lfo/src/lfo.c"\n' })).toEqual([
      'services/fx/tests/fake.c: services/lfo/src/lfo.c',
    ]);
  });

  it('sees the Rust paths of a unit-level crate, from the file and from the crate', () => {
    const text = [
      '#[path = "../../lfo/src/case.rs"]',
      'const A: &str = include_str!("../../lfo/a.txt");',
      'const B: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../lfo/b.txt");',
    ].join('\n');
    expect(reached({ 'services/fx/Cargo.toml': crate('quick'), 'services/fx/tests/file.rs': text })).toEqual([
      'services/fx/tests/file.rs: services/lfo/src/case.rs',
      'services/fx/tests/file.rs: services/lfo/a.txt',
      'services/fx/tests/file.rs: services/lfo/b.txt',
    ]);
  });

  it('judges only crates whose tests are of level test', () => {
    const text = 'const A: &str = include_str!("../../lfo/a.txt");\n';
    expect(
      reached({
        'services/a/Cargo.toml': crate('other'),
        'services/a/tests/t.rs': text,
        'services/b/Cargo.toml': crate('lib'),
        'services/b/tests/t.rs': text,
        'services/c/Cargo.toml': crate('quick'),
        'services/c/tests/packed.rs': text,
      }),
    ).toEqual([]);
  });

  it('sees TypeScript imports and file reads, also through a helper, and no integration test', () => {
    expect(
      reached({
        'services/fx/tests/a.test.ts': "import { h } from './helper';\nreadFileSync('../../lfo/a.json');\n",
        'services/fx/tests/helper.ts': "export { x } from '../../lfo/src/x';\n",
        'services/fx/tests/b.integration.test.ts': "import '../../lfo/src/y';\n",
      }),
    ).toEqual(['services/fx/tests/a.test.ts: services/lfo/a.json', 'services/fx/tests/helper.ts: services/lfo/src/x']);
  });

  it('lets a test read its owner, the SDK, shared data and helpers', () => {
    expect(
      reached({
        'services/fx/tests/a.test.ts': [
          "import '../src/a';",
          "import '../../../sdk/include/a';",
          "import '../../../devices/dt2.toml';",
          "import '../../../runtime/core/vectors/v.json';",
          "import '../../../packages/test-support/src/c';",
        ].join('\n'),
      }),
    ).toEqual([]);
  });

  it('gives a test crate inside a module the module as its owner', () => {
    const files = {
      'runtime/ui/module.toml': '',
      'runtime/ui/host/Cargo.toml': crate('host'),
      'runtime/ui/host/tests/c/fake.c': '#include "../../../src/a.c"\n#include "../../../../input/src/b.c"\n',
    };
    expect(reached(files)).toEqual(['runtime/ui/host/tests/c/fake.c: runtime/input/src/b.c']);
  });

  it('says the line and what to do, and holds the baseline to what is there', () => {
    const root = tree({
      'services/fx/tests/fake.c': '// x\n#include "../../lfo/src/lfo.c"\n',
      [BASELINE]: '["services/fx/tests/gone.c: services/lfo/src/lfo.c"]',
    });
    expect(checkTestReach(root, tables).map((v) => v.where)).toEqual(['services/fx/tests/fake.c:2', BASELINE]);
    writeFileSync(join(root, BASELINE), '["services/fx/tests/fake.c: services/lfo/src/lfo.c"]');
    expect(checkTestReach(root, tables)).toEqual([]);
  });

  it("gives the unit tests among a crate's sources to the crate", () => {
    expect(
      reached({
        'services/fx/Cargo.toml': crate('quick'),
        'services/fx/src/foo/tests/t.rs': 'const A: &str = include_str!("../../bar.txt");\n',
      }),
    ).toEqual([]);
  });

  it('counts a join only on a path that comes from the manifest folder', () => {
    const build = [
      'let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());',
      'manifest.join("../../../a");',
      'PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../b");',
      'let up = manifest.join("..");',
      'up.join("../../c");',
      'std::env::temp_dir().join("../../../d");',
      'scratch.join("../../../e");',
    ].join('\n');
    expect(
      reached({
        'services/fx/tests/host/Cargo.toml': crate('quick'),
        'services/fx/tests/host/build.rs': build,
      })
        .map((e) => e.split(': ')[1])
        .toSorted(),
    ).toEqual(['services/a', 'services/b', 'services/c']);
  });

  it('takes a renamed test or a renamed target as the same reach', () => {
    const was = ['a/tests/t.rs: b/src/x.rs', 'a/tests/u.test.ts: b/src/y'];
    const renamed = new Map([
      ['b/src/new.rs', 'b/src/x.rs'],
      ['b/src/z.ts', 'b/src/y.ts'],
      ['a/tests/v.rs', 'a/tests/t.rs'],
    ]);
    const now = ['a/tests/v.rs: b/src/new.rs', 'a/tests/u.test.ts: b/src/z', 'a/tests/t.rs: c/src/x.rs'];
    expect(grownEntries(now, was, renamed)).toEqual(['a/tests/t.rs: c/src/x.rs']);
  });
});
