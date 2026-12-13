// The class of the change of the runtime's interface between two sources of the repository (a git ref or the working tree):
// the runtime as a whole, and each service's surface on its own. The one classifier: the CLI prints it and the merge gate reads it.
import { parse } from 'smol-toml';
import { classify } from './classify.ts';
import type { Classification } from './classify.ts';
import { readRuntimeInterface } from './runtime-interface.ts';
import { classifyService, surfaceOf } from './service-surface.ts';
import type { Surface } from './service-surface.ts';

/** A snapshot of the repository: `files(dir)` lists the repository-relative paths under `dir`, `read` returns a file's text. */
export interface Source {
  label: string;
  files(dir: string): string[];
  read(file: string): string | undefined;
}

export interface AbiCheck {
  runtime: Classification;
  services: Record<string, Classification>;
}

const need = (source: Source, file: string): string => {
  const text = source.read(file);
  if (text === undefined) throw new Error(`${file} is not in ${source.label}`);
  return text;
};

/** The service manifests of a source: services/<name>/dks/module.toml with `role = "service"` (test services excluded). */
const manifests = (source: Source): string[] =>
  source
    .files('services')
    .filter((f) => /^services\/[^/]+\/dks\/module\.toml$/.test(f))
    .filter((f) => {
      const { module: m } = parse(need(source, f)) as { module: { role?: string; category?: string } };
      return m.role === 'service' && m.category !== 'test';
    });

/**
 * The contract of a source: the files of sdk/decl, or, for a ref from before the folder existed, the one document sdk/sdk.toml
 * (so a base from before the folder can be compared with a head that holds it; drop that case with sdk-split).
 */
const sdkOf = (source: Source): string | Record<string, string> => {
  const paths = source.files('sdk/decl').filter((f) => f.endsWith('.toml'));
  if (paths.length === 0) return need(source, 'sdk/sdk.toml');
  return Object.fromEntries(paths.map((f) => [f.slice('sdk/decl/'.length), need(source, f)]));
};

const surfaces = (source: Source): Map<string, Surface> => {
  const sdk = sdkOf(source);
  return new Map(manifests(source).map((f) => [f, surfaceOf(sdk, need(source, f))]));
};

export function checkAbi(base: Source, head: Source): AbiCheck {
  const runtime = classify(
    readRuntimeInterface(sdkOf(base), need(base, 'runtime/core/abi.toml')),
    readRuntimeInterface(sdkOf(head), need(head, 'runtime/core/abi.toml')),
  );
  const baseSurfaces = surfaces(base);
  const services: Record<string, Classification> = {};
  for (const [file, surface] of surfaces(head)) {
    const was = baseSurfaces.get(file);
    services[surface.service] = was
      ? classifyService(was, surface)
      : { class: 'additive', reasons: [{ id: surface.service, class: 'additive', what: 'new service' }] };
  }
  for (const [file, was] of baseSurfaces) {
    if (!(was.service in services)) {
      services[was.service] = {
        class: 'breaking',
        reasons: [{ id: was.service, class: 'breaking', what: `service removed (${file})` }],
      };
    }
  }
  return { runtime, services };
}
