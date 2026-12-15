// The checks every install of built modules makes before it writes a file, shared by the install over the protocol (`install.ts`) and the plan of a card
// prepared before its first boot (`firmware/card-plan.ts`): a store path the card cannot hold, and the services, port file and refusals of the modules.
import type { HeaderReader } from './header-reader.ts';
import {
  readNeeds,
  resolveServices,
  tableProblem,
  type ResolvedServices,
  type RuntimeIdentity,
  type ServiceRefusal,
} from './services.ts';
import type { InstallDeps, LibraryModule } from './transfer-types.ts';

/** The first of `ids` whose store path `modulePath` refused (`path_error`), or undefined. */
export const longPathOf = (ids: string[], by: Map<string, LibraryModule>): LibraryModule | undefined =>
  ids.map((id) => by.get(id)!).find((m) => m.path_error);

/** The services, the port file and the refusals of `ids` against the providers of `deps`, for the runtime `identity`. */
export function resolveModules(
  reader: HeaderReader,
  ids: string[],
  by: Map<string, LibraryModule>,
  deps: InstallDeps,
  identity: RuntimeIdentity,
): ResolvedServices {
  return resolveServices(
    ids.map((id) => {
      const { bytes } = by.get(id)!;
      return { id, needs: readNeeds(reader, bytes), tableProblem: tableProblem(reader, bytes) };
    }),
    deps.services,
    identity,
    deps.runtimeServices,
    deps.ports,
  );
}

/** What a default-module install reports of a module the service check refused. */
export const refusedText = (r: Pick<ServiceRefusal, 'service' | 'kind'>): string =>
  `not installed: it needs the ${r.service} service and the workbench has no matching one (${r.kind})`;
