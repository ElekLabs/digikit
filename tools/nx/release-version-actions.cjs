// Nx owns version selection and dry-run handling; this adapter only edits our source manifests.
const { VersionActions } = require('nx/release');
const { join } = require('node:path');
const { parse } = require('smol-toml');

function validateVersion(version) {
  if (
    typeof version !== 'string' ||
    !/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version) ||
    version.split('.').some((part) => Number(part) > 255)
  ) {
    throw new Error(
      `Unsupported packed version ${JSON.stringify(version)}: use major.minor.patch with parts 0..255, without prerelease or build metadata`,
    );
  }
}

function snapshot(tree, path, table) {
  const text = tree.read(path, 'utf8');
  if (text === null) throw new Error(`Missing version manifest ${path}`);
  const version = parse(text)[table]?.version;
  validateVersion(version);
  // Edit one scalar, never serialize the TOML: comments, quoting and line endings stay intact.
  let active = false;
  let offset = 0;
  const matches = [];
  for (const line of text.match(/[^\n]*\n|[^\n]+$/g) ?? []) {
    if (/^[ \t]*\[/.test(line))
      active = new RegExp(`^[ \\t]*\\[${table}\\][ \\t]*(?:#[^\\r\\n]*)?\\r?\\n?$`).test(line);
    if (active) {
      const match = /^([ \t]*version[ \t]*=[ \t]*)(["'])([^"'\r\n]*)\2[ \t]*(?:#[^\r\n]*)?\r?\n?$/.exec(line);
      if (match)
        matches.push({ start: offset + match[1].length + 1, end: offset + match[1].length + 1 + match[3].length });
    }
    offset += line.length;
  }
  if (matches.length !== 1 || text.slice(matches[0].start, matches[0].end) !== version) {
    throw new Error(`${path}: expected one single-line quoted [${table}].version; refusing to reformat TOML`);
  }
  return { path, text, version, ...matches[0] };
}

class TomlVersionActions extends VersionActions {
  constructor(releaseGroup, projectGraphNode, finalConfigForProject) {
    super(releaseGroup, projectGraphNode, finalConfigForProject);
    const options = finalConfigForProject.versionActionsOptions ?? {};
    const filename = options.manifestFilename ?? 'module.toml';
    this.versionTable = options.versionTable ?? 'module';
    this.surfaceFile = options.surfaceFile;
    if (!(
      (filename === 'module.toml' && this.versionTable === 'module') ||
      (filename === 'version.toml' && this.versionTable === 'runtime')
    )) {
      throw new Error('Version actions support module.toml [module], or sdk/decl/version.toml [runtime]');
    }
    if (this.surfaceFile !== undefined && !(this.surfaceFile === 'surface.toml' && filename === 'module.toml')) {
      throw new Error('surfaceFile is supported only as surface.toml next to a module.toml service manifest');
    }
    this.validManifestFilenames = [filename];
    this.excludeManifestsFromFormatting = true;
  }

  async init(tree) {
    await super.init(tree);
    if (this.manifestsToUpdate.length !== 1) throw new Error('Expected exactly one canonical version manifest');
    this.manifestPath = this.manifestsToUpdate[0].manifestPath;
  }

  snapshots(tree) {
    return [snapshot(tree, this.manifestPath, this.versionTable)];
  }

  async validate(tree) {
    await super.validate(tree);
    this.snapshots(tree);
  }

  async calculateNewVersion(...args) {
    if (/^\d/.test(args[1])) validateVersion(args[1]);
    const result = await super.calculateNewVersion(...args);
    validateVersion(result.newVersion);
    return result;
  }

  async readCurrentVersionFromSourceManifest(tree) {
    const manifest = this.snapshots(tree)[0];
    return { currentVersion: manifest.version, manifestPath: manifest.path };
  }

  async readCurrentVersionFromRegistry() {
    throw new Error('TOML releases require currentVersionResolver: disk; no registry is used');
  }

  async readDependencies() {
    // Image requires/build/test edges are not versioned manifest dependency declarations.
    // Runtime ranges and loading enforcement are explicitly deferred.
    return [];
  }

  async readCurrentVersionOfDependency() {
    return { currentVersion: null, dependencyCollection: null };
  }

  async updateProjectVersion(tree, newVersion) {
    validateVersion(newVersion);
    const [manifest] = this.snapshots(tree);
    const edited = manifest.text.slice(0, manifest.start) + newVersion + manifest.text.slice(manifest.end);
    tree.write(manifest.path, edited);
    const log = [`${manifest.path}: ${manifest.version} -> ${newVersion}`];
    if (this.versionTable === 'runtime') {
      // A call added since the last release says `since = "next"` (sdk/decl/version.toml): it gets its number here.
      for (const name of tree.children('sdk/decl/imports')) {
        const path = `sdk/decl/imports/${name}`;
        const decl = tree.read(path, 'utf8');
        const stamped = decl.replace(/^(since[ \t]*=[ \t]*)"next"/gm, `$1"${newVersion}"`);
        if (stamped === decl) continue;
        tree.write(path, stamped);
        log.push(`${path}: since "next" is ${newVersion}`);
      }
    }
    if (this.surfaceFile) {
      // The service's committed surface baseline moves with its version (tools/nx/service-surface.mjs).
      const { surfaceOf, renderSurface, serviceName, readDeclFiles } = await import('./service-surface.mjs');
      const { raiseSince } = await import('./service-versions.mjs');
      const service = serviceName(parse(edited));
      // The imports of a service are in its provider's file, or a call in a file of its own.
      // A bump moves the `since` of the service's imports onto the new MINOR (MAJOR from 1.0): a need is the newest `since` called.
      const raised = {};
      for (const name of tree.children('sdk/decl/imports')) {
        const importsPath = `sdk/decl/imports/${name}`;
        const sdk = tree.read(importsPath, 'utf8');
        const text = raiseSince(sdk, service, newVersion);
        if (text === sdk) continue;
        raised[`imports/${name}`] = text;
        tree.write(importsPath, text);
        log.push(`${importsPath}: ${service} import since raised to ${newVersion}'s floor`);
      }
      const path = join(this.projectGraphNode.data.root, this.surfaceFile);
      tree.write(path, renderSurface(surfaceOf({ ...readDeclFiles(tree.root), ...raised }, edited), newVersion));
      log.push(`${path}: surface at ${newVersion}`);
    }
    return log;
  }

  async updateProjectDependencies(_tree, _graph, dependenciesToUpdate) {
    if (Object.keys(dependenciesToUpdate).length) throw new Error('Versioned manifest dependencies are not configured');
    return [];
  }
}

module.exports = TomlVersionActions;
