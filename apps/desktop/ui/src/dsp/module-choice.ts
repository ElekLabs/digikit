// The owner of the module that the DSP page shows. It follows the open workspace, and the workspace keeps each choice.
import { batch, createEffect, createMemo, createSignal, on } from 'solid-js';
import { errorText } from '@digi/error-text';
import type { SavedWorkspace } from '@digi/workbench-core/host/workspace.ts';

export function createModuleChoice(
  workspace: () => SavedWorkspace | undefined,
  keep: () => ((module: string) => Promise<void>) | undefined,
) {
  const [module, setModule] = createSignal('');
  const [error, setError] = createSignal('');
  // a value: a new copy of the same workspace does not undo a choice that it has not kept yet
  const kept = createMemo(() => `${workspace()?.root ?? ''}\n${workspace()?.document.dsp?.module ?? ''}`);
  createEffect(
    on(kept, () => {
      batch(() => {
        setModule(workspace()?.document.dsp?.module ?? '');
        setError('');
      });
    }),
  );
  return {
    module,
    error,
    choose(next: string) {
      if (next === module()) return;
      batch(() => {
        setModule(next);
        setError('');
      });
      const save = keep();
      if (!workspace() || !save) return;
      void save(next).catch((cause) => {
        if (module() === next) setError(`The workspace did not keep the module. ${errorText(cause)}`);
      });
    },
  };
}
