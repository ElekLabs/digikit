// The proof of the cache-key guards: the audit comparison on synthetic inputs, the artifact-reader lint rule, and the declared-artifact list of a
// device-test target (the one the undeclared-artifact guard of tests/regression/runtime/declared-artifacts.ts checks).
import { describe, expect, it } from 'vitest';
import { artifactReaderProblems } from '../check-artifact-readers.mjs';
import { declaredArtifacts } from '../device-test-keys.mjs';
import { readAuditComparison, readAuditMode, readAuditRecording } from '../gate-read-audit.mjs';
import { relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CELLS, READY_FILES, SAMPLES_DIR, readyOverrideVar, syxPath } from '../device-inputs.mjs';
import { compactReport, gapOwner, readyHashed, uncovered } from '../read-audit.mjs';

const repoRoot = resolve(fileURLToPath(import.meta.url), '../../../..');

const inputs = {
  files: ['sdk/decl/version.toml', 'tests/regression/runtime/fixtures.ts', 'modules/a/b/src/x.c'],
  depOutputs: ['dist/modules/dev/gain.dkm'],
};

describe('read audit comparison', () => {
  it('accepts a read the key holds, a dependent output, and ignored paths', () => {
    const audit = {
      reads: [
        'sdk/decl/version.toml',
        'dist/modules/dev/gain.dkm',
        'out/runs/gate/x/trace.json',
        'node_modules/.pnpm/a/b.js',
      ],
      modules: ['tests/regression/runtime/fixtures.ts'],
    };
    expect(uncovered(audit, inputs)).toMatchObject({ reads: [], modules: [] });
  });

  it('accepts a directory listing with an input below it', () => {
    expect(uncovered({ reads: ['modules/a/b/'], modules: [] }, inputs).reads).toEqual([]);
  });

  it('reports a read and a module the key does not hold', () => {
    const audit = {
      reads: ['dist/modules/dev/sine.dkm', 'sdk/decl/version.toml', 'devices/other/'],
      modules: ['tests/regression/runtime/synth.ts'],
    };
    expect(uncovered(audit, inputs)).toMatchObject({
      reads: ['devices/other/', 'dist/modules/dev/sine.dkm'],
      modules: ['tests/regression/runtime/synth.ts'],
    });
  });

  it('counts a foundation and a proxy only when the key holds the proxy, and lists everything else', () => {
    const audit = {
      reads: ['dist/bytes/images-dt2.sha256', 'dist/session-cache/a/b.json', 'runtime/core/memory.toml'],
      modules: ['packages/dk-session/src/bytes.ts', 'packages/dk-session/src/gen_bulk.ts'],
    };
    const held = {
      files: [],
      depOutputs: [],
      patterns: ['dist/bytes/images-x.sha256'],
      foundations: new Set(['{workspaceRoot}/packages/dk-session/src/bytes.ts']),
    };
    expect(uncovered(audit, held)).toMatchObject({
      reads: ['runtime/core/memory.toml'],
      modules: ['packages/dk-session/src/gen_bulk.ts'],
      excluded: { 'proxy:images': { reads: 1 }, 'run-produced': { reads: 1 }, foundation: { modules: 1 } },
    });
    expect(uncovered(audit, { files: [], depOutputs: [] }).reads).toContain('dist/bytes/images-dt2.sha256');
  });
});

describe('compact read audit report', () => {
  const records = [
    {
      testFile: 'a/x.test.ts',
      device: 'unit-a',
      project: 'p',
      target: 't',
      reads: ['sdk/decl/version.toml', 'devices/other/'],
      modules: ['m/y.ts'],
    },
    { testFile: 'b/z.test.ts', device: 'unit-b', reads: ['q'], modules: [] },
  ];

  it('lists one line per uncovered read or module and counts the records without a task', () => {
    const { lines, count } = compactReport(records, () => inputs);
    expect(count).toBe(2);
    expect(lines).toEqual([
      'a/x.test.ts: unit-a: read devices/other/ (p:t): add it to sources/modules of the record in project.json of p',
      'a/x.test.ts: unit-a: module m/y.ts (p:t): add it to sources/modules of the record in project.json of p',
      'read audit: 2 records, 2 uncovered reads, 1 without an Nx task',
      'see docs/TESTING.md "Read audit"',
    ]);
  });
});

describe('per-device proxies', () => {
  const [a, b] = CELLS;
  const rel = (cell) => relative(repoRoot, syxPath(cell));
  const deviceRun = (dev) => ({
    files: [],
    depOutputs: [],
    runtime: [`node tools/nx/device-inputs.mjs --device ${dev}`],
  });

  it('accepts only the firmware of the own device of a device run', () => {
    expect(uncovered({ reads: [rel(a)], modules: [] }, deviceRun(a.dev)).reads).toEqual([]);
    expect(uncovered({ reads: [rel(b)], modules: [] }, deviceRun(a.dev)).reads).toEqual([rel(b)]);
    // a full key (no --device) hashes every cell
    const full = { files: [], depOutputs: [], runtime: ['node tools/nx/device-inputs.mjs'] };
    expect(uncovered({ reads: [rel(a), rel(b)], modules: [] }, full).reads).toEqual([]);
  });

  it('covers the ready files of the own device of a device run, and no other file of out/', () => {
    const withReady = CELLS.filter((cell) => cell.ready);
    const [x, y] = withReady;
    const read = (cell, file = READY_FILES[0]) => `${cell.ready}/${file}`;
    expect(uncovered({ reads: [read(x), read(x, READY_FILES[3])], modules: [] }, deviceRun(x.dev)).reads).toEqual([]);
    expect(uncovered({ reads: [read(y)], modules: [] }, deviceRun(x.dev)).reads).toEqual([read(y)]);
    // a file of the ready dir that device-inputs.mjs does not hash is a gap
    expect(uncovered({ reads: [read(x, 'other.bin')], modules: [] }, deviceRun(x.dev)).reads).toEqual([
      read(x, 'other.bin'),
    ]);
    // the hashing is a runtime input of the device run: without it the read is a gap
    expect(uncovered({ reads: [read(x)], modules: [] }, { files: [], depOutputs: [] }).reads).toEqual([read(x)]);
  });

  it("covers the sample card by a cell that has one, and ignores only the run's own out/ output", () => {
    const [card] = CELLS.filter((cell) => cell.samples);
    const [bare] = CELLS.filter((cell) => !cell.samples);
    const reads = [`${SAMPLES_DIR}/`, `${SAMPLES_DIR}/1-sine220.wav`];
    expect(uncovered({ reads, modules: [] }, deviceRun(card.dev)).reads).toEqual([]);
    expect(uncovered({ reads, modules: [] }, deviceRun(bare.dev)).reads).toEqual([...reads].toSorted());
    const own = ['out/regression/sendfx/1-2/report.json', 'out/runs/imported-page-aB3dEf/index.mjs'];
    expect(uncovered({ reads: own, modules: [] }, deviceRun(card.dev)).reads).toEqual([]);
    const generated = ['out/native/x-audio/gen/PROVENANCE.txt', 'out/runs/old-run/log.txt'];
    expect(uncovered({ reads: generated, modules: [] }, deviceRun(card.dev)).reads).toEqual([...generated].toSorted());
  });

  it('covers the guest key by the test key of the same device only', () => {
    const own = { files: [], depOutputs: [], patterns: [`dist/bytes/daemon-test-${a.dev}.key`] };
    expect(uncovered({ reads: [`dist/bytes/daemon-guest-${a.dev}.key`], modules: [] }, own).reads).toEqual([]);
    expect(uncovered({ reads: [`dist/bytes/daemon-guest-${b.dev}.key`], modules: [] }, own).reads).toEqual([
      `dist/bytes/daemon-guest-${b.dev}.key`,
    ]);
  });

  it('covers a port file by the device glob of the device run', () => {
    const own = { files: [], depOutputs: [], patterns: [`dist/ports/${a.dev}-*.dkport`] };
    expect(uncovered({ reads: [`dist/ports/${a.dev}-x.dkport`], modules: [] }, own).reads).toEqual([]);
    expect(uncovered({ reads: [`dist/ports/${b.dev}-x.dkport`], modules: [] }, own).reads).toEqual([
      `dist/ports/${b.dev}-x.dkport`,
    ]);
  });

  it('refuses the ready proxy when the override variable points the hash elsewhere', () => {
    const [cell] = CELLS.filter((c) => c.ready);
    expect(readyHashed(cell, {})).toBe(true);
    expect(readyHashed(cell, { [readyOverrideVar(cell)]: '/other' })).toBe(false);
  });

  it('names the owner of a gap: the key rules for a generated file, the record for a source', () => {
    expect(['out/native/x', 'dist/bytes/x.key', 'firmware/a.syx'].map((p) => gapOwner(p, 'reads'))).toEqual([
      'keys',
      'keys',
      'keys',
    ]);
    expect(gapOwner('sdk/a.h', 'reads')).toBe('record');
    expect(gapOwner('dist/x', 'modules')).toBe('record');
  });

  it('covers the contract pins by the daemon test key of the device run', () => {
    const pins = { reads: ['packages/emulator/control/contract-pins.json'], modules: [] };
    const own = { files: [], depOutputs: [], patterns: [`dist/bytes/daemon-test-${a.dev}.key`] };
    expect(uncovered(pins, own).reads).toEqual([]);
    expect(uncovered(pins, { files: [], depOutputs: [] }).reads).toEqual(pins.reads);
  });
});

describe('the gate read audit step', () => {
  it('records by default, can fail or be switched off, and leaves a hand-set recording alone', () => {
    expect(readAuditMode({})).toBe('warn');
    expect(readAuditMode({ DIGI_GATE_READ_AUDIT: 'fail' })).toBe('fail');
    expect(readAuditMode({ DIGI_GATE_READ_AUDIT: '0' })).toBe('off');
    expect(readAuditMode({ DIGI_READ_AUDIT: '/x' })).toBe('off');
    expect(readAuditRecording('/t', { DIGI_GATE_READ_AUDIT: '0' })).toBeUndefined();
    expect(readAuditRecording('/t', {})).toEqual({ dir: '/t/reads', env: { DIGI_READ_AUDIT: '/t/reads' } });
  });

  it('compares only when records exist, and warns without failing unless asked', () => {
    const rec = { dir: '/t/reads', env: {} };
    const has = () => true;
    expect(readAuditComparison(rec, 'warn', () => false)).toBeUndefined();
    expect(readAuditComparison(rec, 'warn', has, () => ['nx.log'])).toBeUndefined();
    expect(readAuditComparison(rec, 'warn', has, () => ['a.json'])).toContain('--warn-only');
    expect(readAuditComparison(rec, 'fail', has, () => ['a.json'])).not.toContain('--warn-only');
    expect(readAuditComparison(rec, 'warn', has, () => ['a.json'])).toContain('--out=/t/read-audit.txt');
  });
});

describe('artifact reader lint rule', () => {
  it('flags a direct read of dist/modules and ports, and DIGI_RUNTIME_MODULES, but not comments', () => {
    const text = [
      "const f = path.join(repoRoot(), 'dist/modules/dev/x.dkm');",
      "const p = path.join(root, 'dist/ports-test', leaf);",
      'const d = process.env.DIGI_RUNTIME_MODULES;',
      '// dist/modules is read by moduleArtifact',
      "const ok = path.join(root, 'dist/bytes/images-dev.sha256');",
    ].join('\n');
    expect(artifactReaderProblems('t.ts', text).map((p) => p.split(':')[1])).toEqual(['1', '2', '3']);
  });
});

describe('declared artifacts of a target', () => {
  const recs = [{ modules: ['core/services/fx', 'digikit/debug'], aliases: { 'test/alias': {} } }];
  const opts = {
    narrow: true,
    services: new Set(['fx']),
    moduleId: 'machine/a/own',
    modulesUnderTest: [],
    moduleUnderTestRoots: {},
  };

  it('names every loaded pack and the port files of a service for a narrow key', () => {
    expect(declaredArtifacts(recs, true, opts)).toBe('pack:alias,pack:debug,pack:fx,pack:own,port,port-test');
  });

  it('omits the own pack when the project is not uploadable and ports without a service', () => {
    expect(declaredArtifacts([{ modules: ['digikit/debug'] }], false, opts)).toBe('pack:debug');
  });

  it('declares everything for a full key', () => {
    expect(declaredArtifacts(recs, true, { ...opts, narrow: false })).toBe('*');
  });

  it('adds the module under test pack of a test-only project', () => {
    const modulesUnderTest = {
      ...opts,
      modulesUnderTest: ['core/lfo'],
      moduleUnderTestRoots: { 'core/lfo': { pack: true } },
    };
    expect(declaredArtifacts([], false, modulesUnderTest)).toBe('pack:lfo');
  });
});
