import { Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { projectLabel } from '@digi/workbench-core/audition/project-panel.ts';
import type { TargetTestRun } from './target-test';

/** What the test does with the projects, the user's approval and the start. */
export default function RunOptions(props: { test: TargetTestRun }) {
  const locked = () => props.test.locked();
  const approval = () => {
    if (props.test.readingOriginal()) return 'Reading your project…';
    const project = props.test.original();
    if (!project) return 'Your project is not readable';
    if (project.slot < 0) return 'Save your project in a slot first';
    return `Save project ${projectLabel(project.slot, project.name)}, then run the test`;
  };
  return (
    <>
      <p>The test saves your project, stops playback and loads your project again.</p>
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
            Empty slot (blank: highest)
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
      </div>
      <div class="dsp-actions dsp-run">
        <label>
          <input
            type="checkbox"
            checked={props.test.saved()}
            disabled={!props.test.scenario() || !props.test.saveable() || props.test.rereadingOriginal() || locked()}
            onChange={(event) => props.test.setSaved(event.currentTarget.checked)}
          />
          {approval()}
        </label>
        <Button disabled={!props.test.canRun()} onClick={() => void props.test.run()}>
          Run target test
        </Button>
      </div>
    </>
  );
}
