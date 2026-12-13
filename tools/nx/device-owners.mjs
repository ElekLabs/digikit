// Ownership-based device test selection of the merge gate (`test-subset.mjs --gate`, docs/TESTING.md "Nx gate").
// A device test is a mechanism test on fixtures (owned by the mechanism's project) or a behaviour test (owned by its service or module).
// A changed file selects tests by what owns it, with no tags and no list of ours:
//   1. A device file (devices/<stem>.toml, its companions) names a device: the device runs of that device only (`devices` of the result).
//      An edit of the device's own file that changes only `[patch_sets]` lists and `[capabilities]` words (`deviceSets`, device-tables.mjs) does not select the
//      device: it returns the changed set and capability names per device, and the device runs of that device whose record declares one of them
//      (`patchSets`; `capabilities` and the harness's, `capabilitiesOf`) join (test-subset.mjs `deviceRunsOfChanges`), with the basic device check for a
//      capability. A comment-only edit names neither and selects nothing.
//      A generated port file (a file of `ports/<dev>-<version>/`) is the exception: the entries that differ from the base select the projects that use
//      them (rule 2), unless the change is outside the named entries or in an entry nothing names (`wide`, port-entries.mjs).
//   2. A firmware declaration `ports/fw/<point>.toml` touches the projects that use its changed entries (the use index of port-uses.mjs,
//      from objects, manifests and files, never the `users` lines).
//   3. Any other file belongs to the project with the deepest root containing it (Nx's own rule, from the `nx graph` nodes: nested
//      projects win over their parents). Markdown, surface baselines (isNotBuildFile) and project.json files select nothing; a test source (config/test-source-patterns.json)
//      does not touch its project, it selects the tests that import it (rule 5).
//   4. A touched project P selects the device tests of P itself, of every project whose authored `implicitDependencies` name P (a test
//      project names its module under test there) and of every record whose `modules` list P when P is a fixture project (tests/fixtures/modules/**); a loaded service or real module is not a module under test.
//      A service touched through a port entry or declaration (rule `ports`) selects only the records that also load it (`modules`).
//   5. A changed TypeScript file selects the device test files whose import closure holds it (a harness or test-support helper),
//      unless more than FAN_OUT_LIMIT device test files import it: such a hub file (a dk-session, test-support or devices source) selects
//      the basic device check and the device tests whose project names the file's owning project in `implicitDependencies`, and the gate
//      prints it (`hubs`). A change confined to the files of harness groups (`harnessGroups` in config/gate.json) takes precedence: the
//      group's host contract and device check prove it and its files select no importer and are no hub. A changed test file or a file in a
//      record's `sources` selects that record.
//      A project.json edit is read as data (`projectJsonChange`): fields that cannot change what runs on the device (METADATA_FIELDS) are
//      dropped from base and head; an edit that is equal after that selects nothing and is returned in `metadataOnly`; a changed record
//      selects that record, any other difference (targets, unknown fields, a parse error) selects the whole project.
//   6. A changed path owned by no project, or by a project no test names, selects nothing and is returned in `unowned` / `quiet`,
//      for the gate to print.
// Conformance (`ownedConformance`): the modules whose own source changed, or every conformance task when a file of the shared group
// (`CONFORMANCE_DIR`) changed. Nothing else here forces a wide selection; the full tier (`--all-affected`, `test:full`) stays for that.
import { readFileSync } from 'node:fs';
import { dirname, join, matchesGlob, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { driverSubjectsOf } from './driver-subjects.mjs';
import { isSharedRead } from './device-test-keys.mjs';
import { isNotBuildFile } from './not-build-inputs.mjs';
import { isTestSource } from './test-source.mjs';

export const DEVICES = ['dt2', 'dn2', 'st'];

// The most device test files one gate run selects before it asks for `--wide`; also the most device test files that may import a changed
// TypeScript file before it is a hub (rule 5). `fanOutLimit` in config/gate.json, beside the primary device.
const GATE = JSON.parse(
  readFileSync(join(resolve(dirname(fileURLToPath(import.meta.url)), '..', '..'), 'config/gate.json'), 'utf8'),
);
export const FAN_OUT_LIMIT = GATE.fanOutLimit;

// The harness groups (`harnessGroups` in config/gate.json): `{ name, files, contract, deviceCheck }`. A shared test helper that a host contract drives (the session and the daemon
// client, the FX and project panel helpers, the transfer CLI wrapper) is proved by that contract (a host test, selected by Nx `affected` through its own inputs) and by the
// group's device check, a target of `gate-device-check-basic` with two to four device runs of the primary device; a change confined to them selects none of their importers (test-subset.mjs `selectedPairs`).
export const HARNESS_GROUPS = GATE.harnessGroups;
/** The name of the harness group that holds `file`, or undefined. */
export const harnessGroupOf = (file, groups = HARNESS_GROUPS) =>
  groups.find((g) => g.files.some((pattern) => matchesGlob(file, pattern)))?.name;

/**
 * Who imports a group file, and whether the group's check can stand for them: the one owner of the rule that makes a change to a group file group-only.
 * `importersOf(file)`: the modules that import `file`, transitively and through barrels (ts-imports.mjs `importersIndex`). A test file (`*.test.ts`) is no importer here:
 * a host test is selected by Nx `affected` through its own inputs, a device test is what the group's device check stands for. Every other importer must be
 *   - a file of the same group, or matched by `consumers` of the group (helpers the group's check accepts to prove, declared in config/gate.json); or
 *   - a file of a group named in `dependents` of the group: that group's contract and device check join (`joins`); or
 *   - nothing of the above, a `leak`: the change falls back to today's rules (the importers' device tests, the basic device check).
 * A group with `api: true` is a shared API proved by its contract (the session, the daemon client): its importers are not looked at.
 * Returns `{ group, joins, leaks, undeclared }`: `undeclared` are the importers in another group that `dependents` does not name (the static check fails on them; selection joins them anyway).
 */
export const groupImporters = (file, importersOf, groups = HARNESS_GROUPS) => {
  const own = harnessGroupOf(file, groups);
  const group = groups.find((g) => g.name === own);
  const result = { group: own, joins: [], leaks: [], undeclared: [] };
  if (!group || group.api) return result;
  for (const importer of importersOf(file)) {
    if (/\.test\.[cm]?tsx?$/.test(importer)) continue;
    const theirs = harnessGroupOf(importer, groups);
    if (theirs === own) continue;
    if ((group.consumers ?? []).some((pattern) => matchesGlob(importer, pattern))) continue;
    if (!theirs) result.leaks.push(importer);
    else {
      if (!result.joins.includes(theirs)) result.joins.push(theirs);
      if (!(group.dependents ?? []).includes(theirs)) result.undeclared.push(importer);
    }
  }
  return result;
};

export const stemOf = (file) =>
  file
    .split('/')
    .at(-1)
    .replace(/\.device\.test\.ts$/, '');

/** The project with the deepest root containing `file` (a `.` root owns nothing), or undefined. `projects`: [{ name, root }]. */
export const ownerOf = (file, projects) => {
  let best;
  for (const p of projects) {
    if (p.root === undefined || p.root === '.' || p.root === '') continue;
    if (file !== p.root && !file.startsWith(`${p.root}/`)) continue;
    if (!best || p.root.length > best.root.length) best = p;
  }
  return best;
};

// Markdown, surface baselines (isNotBuildFile), project.json and a file below a test source rule select nothing as product of their project.
const isProduct = (file, root) => {
  const rel = file.slice(root.length + 1);
  return (
    !file.endsWith('.device.test.ts') && !isNotBuildFile(file) && !file.endsWith('/project.json') && !isTestSource(rel)
  );
};

// The leaf targets of a record file, one per device: `<tier>--<file>--<dev>`, or `<tier>--<dev>` for a one-file project. The tier is the
// merge tier `test-device` or the full tier `test-device-full`.
export const leavesOf = (file, targets, tier = 'test-device') => {
  const have = new Set(targets);
  const stem = stemOf(file);
  return DEVICES.flatMap((dev) =>
    [`${tier}--${stem}--${dev}`, `${tier}--${dev}`].filter((t) => have.has(t)).slice(0, 1),
  );
};

// Whether a record file runs only in the full tier: it has `test-device-full` leaves.
export const fullTierOnly = (file, targets) => leavesOf(file, targets, 'test-device-full').length > 0;

// Fields of a project.json that cannot change what a device test runs: the record's tags, its incidental list (loaded, not exercised),
// its text-only reason (firmwareOnly), and the project's implicitDependencies (they name modules under test: a module under test edit moves selection of
// later changes, not the test).
export const METADATA_FIELDS = { record: ['tags', 'incidental', 'firmwareOnly'], project: ['implicitDependencies'] };

const canonical = (v) =>
  JSON.stringify(v, (_, x) =>
    x && typeof x === 'object' && !Array.isArray(x)
      ? Object.fromEntries(
          Object.keys(x)
            .sort()
            .map((k) => [k, x[k]]),
        )
      : x,
  );

const recordKey = (rec) =>
  canonical(Object.fromEntries(Object.entries(rec).filter(([k]) => !METADATA_FIELDS.record.includes(k))));

const dropFields = (json) => {
  const rest = Object.fromEntries(Object.entries(json).filter(([k]) => !METADATA_FIELDS.project.includes(k)));
  const records = (json.metadata?.runtimeAcceptance ?? []).map(recordKey);
  if (rest.metadata) {
    rest.metadata = { ...rest.metadata };
    delete rest.metadata.runtimeAcceptance;
  }
  return { rest: canonical(rest), records };
};

/** What a project.json edit changes on the device: { metadataOnly: true } or { records: Set of canonical changed records, all: bool }.
 * `before`/`after`: file text or null (a new or deleted file). A parse error counts as a change of the whole project. */
export const projectJsonChange = (before, after) => {
  let a;
  let b;
  try {
    a = before === null ? null : dropFields(JSON.parse(before));
    b = after === null ? null : dropFields(JSON.parse(after));
  } catch {
    return { metadataOnly: false, all: true, records: new Set() };
  }
  if (!a || !b) return { metadataOnly: false, all: true, records: new Set() };
  if (a.rest !== b.rest) return { metadataOnly: false, all: true, records: new Set() };
  const old = new Set(a.records);
  const records = new Set(b.records.filter((r) => !old.has(r)));
  return { metadataOnly: !records.size && a.records.length === b.records.length, all: false, records };
};

// The names a record's module under test is made of: its project, the authored implicit dependencies of the project, the modules it loads.
// A loaded module selects the test only when it is a fixture (tests/fixtures/modules/**): a service or real module a test loads is
// not its module under test (most tests load machines.dks), the test names its module under test in implicitDependencies.
const FIXTURE_ROOT = 'tests/fixtures/modules/';
const SERVICE_ROOT = 'services/';
const isService = (project) => project?.root?.startsWith(SERVICE_ROOT) === true;
// The service directory (`services/<name>`) a project root is in, or undefined.
const serviceDirOf = (root) => (root?.startsWith(SERVICE_ROOT) ? root.split('/').slice(0, 2).join('/') : undefined);
// Whether a record may load the service `service`: by `modules`, by the members of its patch sets, by a file or source of the record inside the
// service, or by a target dependency of the project. A record whose load route cannot be told is kept: only a record that has a `modules` list,
// no patch sets and no other route is dropped.
const mayLoad = (project, rec, service) => {
  if ((rec.modules ?? []).includes(service.name) || rec.patchSets !== undefined) return true;
  if (!Array.isArray(rec.modules)) return true;
  const inside = (f) => f === service.root || f.startsWith(`${service.root}/`);
  if ([...(rec.files ?? []).map((f) => `${project.root}/${f}`), ...(rec.sources ?? [])].some(inside)) return true;
  return Object.values(project.targetDeps ?? {}).some((deps) => deps.some((d) => String(d).includes(service.name)));
};
const moduleUnderTestNames = (project, rec, byName) =>
  new Set([
    project.name,
    ...(project.modulesUnderTest ?? []),
    ...(rec.modules ?? []).filter((m) => byName.get(m)?.root?.startsWith(FIXTURE_ROOT)),
  ]);

/** Changed paths -> the device tests they select.
 * `projects`: [{ name, root, modules under test (authored implicitDependencies), targets, metadata }] (the nodes of the Nx graph).
 * `opts.changed`: repository-relative changed files. `opts.roots`: the live changed files of each reached device run (explain.mjs `reachRoots`: `Map(task id -> { direct, built })`).
 * `opts.projectJsonOf(file)`: { before, after } texts of a changed project.json (null when absent); without it a project.json selects nothing.
 * `opts.portDevices(file)`: devices named by the changed entries of a firmware declaration file (`devices = [...]`; none for an entry of every device).
 * `opts.portUsers(file)`: project names of a firmware declaration file; `opts.portWide(file)`: true for one that was deleted or does not parse. `opts.portEntries(file)`: { users, wide } of a generated port file, or undefined. `opts.deviceOf(file)`: the device a device file names.
 * Returns { tests: [{ project, file, named, changed, why: [{ rule, file, detail }], dsp, targets }], mapped: [{ file, project }], devices: string[], unowned:
 * [{ file, why }], deviceSets: { <device>: [changed patch set names] }, metadataOnly: [{ file, project }], hubs, groupOnly }. */
export const ownershipSelection = (
  projects,
  {
    changed,
    roots,
    portUsers,
    portEntries,
    portDevices,
    portWide,
    deviceOf,
    deviceSets,
    projectJsonOf,
    serviceClass,
    importersOf,
    allChanged = changed,
    groups = HARNESS_GROUPS,
  },
) => {
  const byName = new Map(projects.map((p) => [p.name, p]));
  const touched = new Map(); // project name -> files
  const mapped = [];
  const unowned = [];
  const metadataOnly = [];
  const changedRecords = new Map(); // project name -> canonical changed records of its project.json
  const devices = new Set();
  const setFiles = []; // the changed device files that selected by patch sets
  const setChanges = new Map(); // device -> Set of the patch set names an edit of its own file changed
  const capChanges = new Map(); // device -> Set of the capability names an edit of its own file changed
  const deviceRunDevices = new Set(); // devices whose device runs join the selected tests (a port entry of the device changed)
  // project name -> [{ file, rule }]: `rule` is why the file touches the project (`owner`, or `ports` for a firmware declaration)
  const touch = (name, file, rule = 'owner') => touched.set(name, [...(touched.get(name) ?? []), { file, rule }]);
  const touchPortUsers = (file, users, why) => {
    const known = users.filter((u) => byName.has(u));
    for (const u of known) touch(u, file, 'ports');
    for (const u of users.filter((u) => !byName.has(u)))
      unowned.push({ file, why: `user ${u} of the port file is no project` });
    if (!users.length && why) unowned.push({ file, why });
    known.forEach((u) => mapped.push({ file, project: u }));
  };
  for (const file of changed) {
    const entries = portEntries?.(file);
    if (entries && !entries.wide) {
      const dev = deviceOf?.(file);
      if (dev) deviceRunDevices.add(dev);
      touchPortUsers(file, entries.users);
      continue;
    }
    const device = deviceOf?.(file);
    if (device) {
      const change = deviceSets?.(file);
      if (change && !change.wide) {
        setFiles.push(file);
        setChanges.set(device, new Set([...(setChanges.get(device) ?? []), ...change.sets]));
        capChanges.set(device, new Set([...(capChanges.get(device) ?? []), ...change.capabilities]));
        mapped.push({
          file,
          project: `device ${device} patch sets ${change.sets.join(' ') || '(none)'}, capabilities ${change.capabilities.join(' ') || '(none)'}`,
        });
        continue;
      }
      devices.add(device);
      mapped.push({ file, project: `device ${device}` });
      continue;
    }
    if (/^ports\/fw\/[^/]+\.toml$/.test(file)) {
      if (portWide?.(file)) {
        // a deleted or unreadable declaration file: nobody can say what it changed, so every device run of every device runs
        DEVICES.forEach((d) => devices.add(d));
        mapped.push({ file, project: 'every device' });
        continue;
      }
      for (const d of portDevices?.(file) ?? []) deviceRunDevices.add(d);
      touchPortUsers(file, portUsers?.(file) ?? [], 'the port file names no users');
      continue;
    }
    const owner = ownerOf(file, projects);
    if (!owner) {
      if (!isNotBuildFile(file)) unowned.push({ file, why: 'no project owns it' });
      continue;
    }
    mapped.push({ file, project: owner.name });
    if (file === `${owner.root}/project.json` && projectJsonOf) {
      const { before, after } = projectJsonOf(file);
      const change = projectJsonChange(before, after);
      if (change.metadataOnly) metadataOnly.push({ file, project: owner.name });
      else if (change.all) touch(owner.name, file);
      else changedRecords.set(owner.name, { file, records: change.records });
      continue;
    }
  }
  // The group-only predicate (the one: test-subset.mjs reads it too): every changed file, governed by an area or not, is a closed group file or a document:
  // a group file none of whose importers leaves its group (`groupImporters`). A leaking group file keeps today's rules, and so does the rest of the change.
  const harnessFiles = changed.filter((f) => harnessGroupOf(f, groups));
  const reach = new Map(
    allChanged
      .filter((f) => harnessGroupOf(f, groups))
      .map((f) => [f, groupImporters(f, importersOf ?? (() => []), groups)]),
  );
  const groupOnly =
    reach.size > 0 && allChanged.every((f) => (reach.has(f) && !reach.get(f).leaks.length) || f.endsWith('.md'));
  const groupNames = groupOnly ? [...new Set([...reach].flatMap(([, r]) => [r.group, ...r.joins]))] : [];
  const groupLeaks = [...reach].filter(([, r]) => r.leaks.length).map(([file, r]) => ({ file, leaks: r.leaks }));
  // The changed files a device run is reached by (explain.mjs `reachRoots`): the files its key lists (`direct`) and the files whose built bytes it loads (`built`).
  // A file selects a record when the record lists it, when it is no shared read of the key (the environment) or when its owner is a module under test of the record
  // (a built file, or the owner's own file). The files of rules 1 and 2, of an area and of a closed harness group select no run by this rule.
  const changedSet = new Set(changed);
  const handled = (f) =>
    !changedSet.has(f) ||
    !!deviceOf?.(f) ||
    /^ports\/fw\/[^/]+\.toml$/.test(f) ||
    (portEntries?.(f) && !portEntries(f).wide) ||
    (groupOnly && harnessGroupOf(f, groups));
  const serviceNotes = new Map(); // service dir -> the line the gate prints
  let breaking = false;
  const candidates = []; // { project, rec, file, why: [{ rule, file, detail }], direct: [files] }
  const hubCount = new Map(); // file -> Set of `project file` of the device test files it reaches by its key alone
  for (const project of projects) {
    const { name, root, targets } = project;
    for (const rec of project.metadata?.runtimeAcceptance ?? []) {
      const modulesUnderTest = moduleUnderTestNames(project, rec, byName);
      const own = new Set([
        ...(rec.files ?? []).map((f) => `${root}/${f}`),
        ...(rec.sources ?? []),
        ...driverSubjectsOf([rec]),
      ]);
      const edited = changedRecords.get(name);
      for (const file of rec.files ?? []) {
        let leaves = leavesOf(file, targets);
        // A full-tier-only file (tag tier:full) has test-device-full--<dev> targets and no merge leaves: Nx reaches them like any run.
        if (!leaves.length && fullTierOnly(file, targets)) leaves = leavesOf(file, targets, 'test-device-full');
        if (!leaves.length)
          throw new Error(
            `${name}: runtimeAcceptance record for ${file} has no device leaf targets (test-device--<file>--<dev>)`,
          );
        const direct = new Set();
        const built = new Set();
        for (const leaf of leaves) {
          const got = roots?.get(`${name}:${leaf}`);
          got?.direct.forEach((f) => direct.add(f));
          got?.built.forEach((f) => built.add(f));
        }
        const why = [];
        const keyOnly = [];
        for (const f of [...direct, ...built]) {
          if (handled(f)) continue;
          if (direct.has(f) && !isSharedRead(f)) hubCount.set(f, (hubCount.get(f) ?? new Set()).add(`${name} ${file}`));
          if (f === `${root}/project.json`) {
            if (edited?.records.has(recordKey(rec))) why.push({ rule: 'record', file: f, detail: name });
            continue;
          }
          if (own.has(f)) {
            why.push({ rule: 'record', file: f, detail: name });
            continue;
          }
          const owner = ownerOf(f, projects);
          if (owner && modulesUnderTest.has(owner.name) && isProduct(f, owner.root)) {
            // A service's own edit selects the records of its own projects (its tests and contract suite) when its surface class is none or
            // additive; the projects that name it join when the class is breaking or unknown (`serviceClass(name)`: the runtime-abi class).
            const dir = owner.name !== name && isService(owner) ? serviceDirOf(owner.root) : undefined;
            if (dir && !root.startsWith(`${dir}/`)) {
              const cls = serviceClass?.(dir.slice(SERVICE_ROOT.length));
              if (cls === 'none' || cls === 'additive') {
                serviceNotes.set(dir, `service ${dir.slice(SERVICE_ROOT.length)} ${cls}: its own tests only`);
                continue;
              }
              serviceNotes.set(
                dir,
                `service ${dir.slice(SERVICE_ROOT.length)} ${cls ?? 'class unknown'}: the tests that name it run too`,
              );
              if (cls === 'breaking') breaking = true;
            }
            why.push({ rule: 'owner', file: f, detail: owner.name });
          } else if (direct.has(f) && !isSharedRead(f)) keyOnly.push(f);
        }
        // A service a port entry reaches selects the records that load it and name it as a module under test, not every record naming it.
        for (const [p, entries] of touched)
          if (modulesUnderTest.has(p))
            for (const { file: f, rule } of entries)
              if (rule !== 'ports' || p === name || !isService(byName.get(p)) || mayLoad(project, rec, byName.get(p)))
                why.push({ rule, file: f, detail: p });
        candidates.push({ project, rec, file, why, keyOnly, fullTier: !leavesOf(file, targets).length });
      }
    }
  }
  // A file the keys of more than FAN_OUT_LIMIT device test files hold is a hub: it selects the basic device check and the device tests whose project names the
  // file's owning project in `implicitDependencies` (a change confined to group files is no hub: it never reaches this point).
  const hubs = [];
  const hubFiles = new Set();
  for (const [file, set] of hubCount) {
    if (set.size <= FAN_OUT_LIMIT) continue;
    const owner = ownerOf(file, projects);
    const namers = owner ? projects.filter((p) => (p.modulesUnderTest ?? []).includes(owner.name)) : [];
    hubs.push({ file, count: set.size, project: owner?.name, namers: namers.map((p) => p.name) });
    hubFiles.add(file);
  }
  // The device tests of the projects that name a hub file's owner as their module under test select it by that name, whether or not their key holds the file.
  for (const hub of hubs)
    for (const c of candidates)
      if (hub.namers.includes(c.project.name)) c.why.push({ rule: 'hub', file: hub.file, detail: hub.project });
  const tests = [];
  for (const { project, rec, file, why, keyOnly, fullTier } of candidates) {
    for (const f of keyOnly) if (!hubFiles.has(f)) why.push({ rule: 'imports', file: f, detail: file });
    // A full-tier-only file runs in the merge gate for its own files and imports only, not for a module under test, port or hub change.
    const reasons = fullTier ? why.filter((w) => w.rule === 'record' || w.rule === 'imports') : why;
    if (!reasons.length) continue;
    tests.push({
      project: project.name,
      file,
      named: [],
      changed: [...new Set(reasons.map((w) => w.file))],
      why: reasons,
      dsp: rec.dsp ?? 'zero',
      targets: leavesOf(file, project.targets, fullTier ? 'test-device-full' : 'test-device'),
      everyDevice: rec.everyDevice === true,
    });
  }
  const hubNotes = hubs.map(
    (h) =>
      `${h.file}: reaches ${h.count} device test files by its key (limit ${FAN_OUT_LIMIT}), a hub: selects the basic device check and the ${tests.filter((t) => t.changed.includes(h.file)).length} device test files of the projects naming ${h.project ?? 'no project'}`,
  );
  return {
    tests,
    mapped,
    devices: [...devices],
    deviceSetFiles: setFiles,
    deviceSets: Object.fromEntries([...setChanges].map(([dev, sets]) => [dev, [...sets].sort()])),
    deviceCapabilities: Object.fromEntries([...capChanges].map(([dev, names]) => [dev, [...names].sort()])),
    deviceRunDevices: [...deviceRunDevices],
    unowned,
    metadataOnly,
    hubs,
    hubNotes,
    harnessFiles,
    groupOnly,
    groupNames,
    groupLeaks,
    serviceNotes: [...serviceNotes.values()],
    breaking,
  };
};

/**
 * The folder every conformance cell runs (device-tests.mjs `conformanceTarget`: the cell's key holds its import closure). It is the
 * shared group of the cells: an edit of a file in it (load.ts, the manifests, the lifecycle) selects every conformance task `affected`
 * reaches, not only the cell of the module the file is owned by.
 */
export const CONFORMANCE_DIR = 'tests/conformance/';

/** The `project:test-conformance` tasks among `affected` of the modules whose own source changed (deepest owner, product files), or all of them when the shared conformance files changed. */
export const ownedConformance = (affected, projects, changed) => {
  const shared = changed.some((f) => f.startsWith(CONFORMANCE_DIR) && f.endsWith('.ts') && !isNotBuildFile(f));
  if (shared) return [...affected].filter((id) => id.endsWith(':test-conformance'));
  const roots = new Map(projects.map((p) => [p.name, p.root]));
  const owned = new Set(
    changed
      .map((file) => ownerOf(file, projects))
      .filter(Boolean)
      .map((p) => p.name),
  );
  return [...affected].filter((id) => {
    if (!id.endsWith(':test-conformance')) return false;
    const name = id.slice(0, -':test-conformance'.length);
    const root = roots.get(name);
    return (
      root !== undefined &&
      owned.has(name) &&
      changed.some((f) => ownerOf(f, projects)?.name === name && isProduct(f, root))
    );
  });
};
