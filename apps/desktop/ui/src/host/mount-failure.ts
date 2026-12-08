import { WorkspaceMountError, type MountFailureKind } from '@digi/workbench-core/host/workspace.ts';

/** What `workspace_mount` rejects with, as the page gets it: `{ kind, message }` becomes the typed error; anything else (the bridge itself) stays as it is. */
export function mountFailure(failure: unknown): unknown {
  if (typeof failure === 'object' && failure !== null && 'kind' in failure && 'message' in failure)
    return new WorkspaceMountError(failure.kind as MountFailureKind, String(failure.message));
  return failure;
}
