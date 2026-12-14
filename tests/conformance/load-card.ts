import { seededCard, serviceEntries } from '@digi/regression/runtime/card-builder.ts';
import { cardNeedsPortFile, type Device } from '@digi/test-support';
import { DEBUG_MODULE } from '@digi/regression/runtime/debug-module.ts';
import { cardPortFile } from '@digi/regression/runtime/service-files.ts';
import { moduleArtifact, moduleStorePath } from '@digi/regression/runtime/module-artifact.ts';

/**
 * The card of a load-from-card cell: the debug module and the module, none selected, the services the module needs and the port file, built once into the card cache.
 * The store paths are those of an upload (`moduleStorePath`), so the cell checks the card's file set as it checks an uploaded one.
 */
export function loadCard(device: Device, moduleId: string): () => Promise<string> {
  return () => {
    const { modules, services, port } = loadCardFiles(device, moduleId);
    return seededCard(device, { kind: 'conformance-load', modules, services, port, selection: [] });
  };
}

/** The files of that card: modules by name below `digikit/modules`, services and the port file as store entries (`name` is the store path of a service or port file). */
export function loadCardFiles(device: Device, moduleId: string) {
  const ids = [...new Set([DEBUG_MODULE, moduleId])];
  const paths = ids.map((id) => moduleStorePath(device, id));
  const modules = ids.map((id, i) => ({ name: paths[i]!.replace(/^modules\//, ''), file: moduleArtifact(device, id) }));
  const services = serviceEntries(device, modules.map((m) => m.file));
  return { modules, services, port: cardNeedsPortFile(services) ? cardPortFile(device) : undefined, storePaths: paths };
}
