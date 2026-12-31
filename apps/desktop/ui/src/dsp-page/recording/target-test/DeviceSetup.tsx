import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { provisionText, type ProvisionNeed } from '@digi/workbench-core/audition/provision.ts';
import { projectLabel } from '@digi/workbench-core/audition/project-panel.ts';
import type { TargetTestRun } from './target-test';

/** What the device needs before a test: modules to install, a project to restore, a wait to end. */
export default function DeviceSetup(props: { test: TargetTestRun }) {
  return (
    <>
      <Modules test={props.test} />
      <LeftProject test={props.test} />
      <Show when={props.test.notice()}>
        {(text) => (
          <div class="dsp-actions dsp-run">
            <p role="status">{text()}</p>
            <Button onClick={() => props.test.stopWaiting()}>Stop Waiting</Button>
          </div>
        )}
      </Show>
    </>
  );
}

function Modules(props: { test: TargetTestRun }) {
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
        <p role="status">Checking device modules…</p>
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
            disabled={props.test.session.busy() || props.test.phase() !== 'idle' || props.test.rereadingSetup()}
            onClick={() => void props.test.install()}
          >
            {props.test.phase() === 'installing' ? 'Installing…' : 'Install and restart'}
          </Button>
        </div>
      </Show>
    </>
  );
}

/** The project that an interrupted run left on the device. */
function LeftProject(props: { test: TargetTestRun }) {
  return (
    <Show when={props.test.pending()}>
      {(left) => {
        const originalName = () => left().slots.find((entry) => entry.slot === left().originalSlot)?.name;
        const label = () => projectLabel(left().originalSlot, originalName());
        return (
          <div class="dsp-actions dsp-run">
            <p role="alert" class="dsp-fail">
              An earlier run left{' '}
              {left().testSlot >= 0 ? `the test project (slot ${left().testSlot + 1})` : 'its new test project'} on a{' '}
              {left().device}. Original project: {label()}.
            </p>
            <Button
              disabled={props.test.session.busy() || props.test.phase() !== 'idle' || props.test.rereadingPending()}
              onClick={() => void props.test.restore()}
            >
              Restore original project {label()}
            </Button>
          </div>
        );
      }}
    </Show>
  );
}
