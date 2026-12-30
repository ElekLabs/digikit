// Discovery shared by the rig suite and the Nx projects that run its fixed cases.
export const CONFORMANCE_ROOTS = ['modules', 'runtime', 'services', 'tests/fixtures/modules'];

/** @type {Record<string, [string, string, string, string, string]>} */
export const NEGATIVE_VARIANTS = {
  'test/dyn-guard-nan#overrun': [
    'src/dsp/overrun.s',
    '_ov_render',
    '_ov_note_on',
    '_ov_desc',
    'wrote memory it does not own',
  ],
};

export const dspSourcePaths = (manifest, device) =>
  (manifest.object ?? [])
    .filter((object) => (object.devices ?? [device]).includes(device))
    .filter((object) => (object.requires?.dsp ?? 'sharc') === 'sharc')
    .flatMap((object) =>
      (object.sources ?? []).filter(
        (source) => source.endsWith('.s') && ['dsp', 'sharc'].some((part) => source.split('/').includes(part)),
      ),
    );

/** Machine fixtures whose render does nothing (it ends the voice at once and writes no block): commit, page-drawing and claim fixtures, with no sound to check. */
const SILENT_MACHINES = new Set(['test/commit-demo', 'test/glyph-params', 'test/glyph-set', 'test/sample-table']);

/** The two rig suites already exclude these runtime fault and commit fixtures. */
export function conformanceKind(manifest) {
  const id = manifest.module.id;
  if (id.startsWith('core/')) return null;
  if (
    !SILENT_MACHINES.has(id) &&
    ((manifest.module.type === 'machine' && manifest.machine?.length) ||
      manifest.entry?.some((entry) => entry.registry === 'voices' && typeof entry.pc === 'string'))
  )
    return 'machine';
  if (id !== 'test/dyn-fx-hang' && manifest.module.type === 'fx' && manifest.fx?.length) return 'fx';
  return null;
}

export const negativeVariantsOf = (id) =>
  Object.keys(NEGATIVE_VARIANTS).filter((variant) => variant.startsWith(id + '#'));
