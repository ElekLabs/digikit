import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { provisionText, type ProvisionNeed } from '@digi/workbench-core/audition/provision.ts';
import type { TargetTestRun } from './target-test';

/** What the device needs before a test: modules to install. */
export default function DeviceSetup(props: { test: TargetTestRun }) {
  const refusal = () => {
    const plan = props.test.setup();
    return plan && !plan.ok ? plan.error : undefined;
  };
  const needed = (): ProvisionNeed[] => {
    const plan = props.test.setup();
    return plan?.ok ? plan.needed : [];
  };
  return (
    <>
      <Show when={props.test.checkingSetup()}>
        <p role="status">Checking modules…</p>
      </Show>
      <Show when={refusal()}>
        {(reason) => (
          <p class="dsp-fail" role="alert">
            {reason()}
          </p>
        )}
      </Show>
      <Show when={needed().length}>
        <div class="dsp-actions dsp-run">
          <p role="alert">
            {provisionText(needed())} (
            {needed()
              .map((need) => `${need.id}: ${need.why}`)
              .join('; ')}
            )
          </p>
          <Button
            disabled={props.test.locked() || props.test.rereadingSetup()}
            onClick={() => void props.test.install()}
          >
            Install and restart
          </Button>
        </div>
      </Show>
    </>
  );
}
