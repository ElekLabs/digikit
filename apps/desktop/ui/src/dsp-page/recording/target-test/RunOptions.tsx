import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { projectLabel } from '@digi/workbench-core/audition/project-panel.ts';
import type { TargetTestRun } from './target-test';

/** What the test does with the projects, the user's approval and the start. */
export default function RunOptions(props: { test: TargetTestRun }) {
  const locked = () => props.test.session.busy() || props.test.phase() === 'reading';
  const current = () => {
    if (props.test.readingOriginal()) return '…';
    const project = props.test.original();
    if (!project) return 'not readable';
    return project.slot < 0 ? 'none saved' : projectLabel(project.slot, project.name);
  };
  return (
    <>
      <p>
        Saves your project, runs in a new project, then loads your project again and discards the test project. Stops
        the transport. If the device refuses, load your project on the device.
      </p>
      <div class="dsp-actions dsp-run">
        <label>
          <input
            type="checkbox"
            checked={props.test.keep()}
            disabled={locked()}
            onChange={(event) => props.test.setKeep(event.currentTarget.checked)}
          />
          Keep the test project
        </label>
        <Show when={props.test.keep()}>
          <label>
            Test slot (blank: highest empty)
            <input
              type="number"
              min="1"
              max="128"
              value={props.test.testSlot()}
              disabled={locked()}
              onInput={(event) => props.test.setTestSlot(event.currentTarget.value)}
            />
          </label>
        </Show>
        <p>Current project: {current()}</p>
      </div>
      <Show when={props.test.keep()}>
        <p>The test slot must be empty.</p>
      </Show>
      <div class="dsp-actions dsp-run">
        <label>
          <input
            type="checkbox"
            checked={props.test.saved()}
            disabled={!props.test.scenario() || !props.test.saveable() || props.test.rereadingOriginal() || locked()}
            onChange={(event) => props.test.setSaved(event.currentTarget.checked)}
          />
          {props.test.saveable()
            ? `Save project ${props.test.original()!.slot + 1} ${props.test.original()!.name ?? ''} first, then run the test`
            : 'Save the current project first'}
        </label>
        <Button disabled={!props.test.canRun()} onClick={() => void props.test.run()}>
          Run Target Test
        </Button>
      </div>
    </>
  );
}
