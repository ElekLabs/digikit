import { For, Show } from 'solid-js';
import { Button } from '@digi/module-ui/ui';
import { projectLabel } from '@digi/workbench-core/audition/project-panel.ts';
import type { RecordingSession } from '../recording-session';
import { namedTake } from '../takes';
import TakeReview from '../TakeReview';
import type { TargetReport, TargetTestRun } from './target-test';

/** The saved files and the report of the last run. */
export default function TestReport(props: { session: RecordingSession }) {
  const test = () => props.session.test;
  return (
    <>
      <Show when={test().artifacts()}>{(saved) => <Artifacts test={test()} saved={saved()} />}</Show>
      <Show when={test().report()} keyed>
        {(current) => <Report session={props.session} report={current} />}
      </Show>
    </>
  );
}

function Artifacts(props: { test: TargetTestRun; saved: { folder?: string; error?: string } }) {
  return (
    <>
      <Show when={props.saved.folder}>
        {(folder) => (
          <p role="status">
            Takes and report saved in {folder()}{' '}
            <Show when={props.test.canOpenFolder()}>
              <Button onClick={() => void props.test.openFolder(folder())}>Open report folder</Button>
            </Show>
          </p>
        )}
      </Show>
      <Show when={props.saved.error}>
        {(reason) => (
          <p class="dsp-fail" role="alert">
            Did not save the takes and report. {reason()}
          </p>
        )}
      </Show>
    </>
  );
}

function Report(props: { session: RecordingSession; report: TargetReport }) {
  return (
    <>
      <div class="dsp-actions dsp-run">
        <p role="status">
          {props.report.name} ·{' '}
          <strong class={`dsp-${props.report.outcome}`}>{props.report.outcome.toUpperCase()}</strong>
        </p>
        <Button onClick={() => void props.session.test.saveReport(props.report)}>Save target report</Button>
      </div>
      <Show when={props.report.project}>{(project) => <Projects project={project()} />}</Show>
      <Show when={props.report.restoration.error}>
        {(error) => (
          <p role="alert" class="dsp-fail">
            Did not restore send to {props.report.restoration.initial}. {error()}
          </p>
        )}
      </Show>
      <Show when={props.report.restoration.observed !== undefined}>
        <p>Track 1 send restored to {props.report.restoration.observed}.</p>
      </Show>
      <Show when={!props.session.test.locked() && props.report.takes} keyed>
        {(takes) => (
          <TakeReview
            speaker={props.session.speaker}
            dry={takes.dry && namedTake(takes.dry)}
            wet={takes.wet && namedTake(takes.wet)}
            save={(take, kind) => void props.session.takes.save(take, kind)}
          />
        )}
      </Show>
    </>
  );
}

function Projects(props: { project: NonNullable<TargetReport['project']> }) {
  const original = () => projectLabel(props.project.originalSlot, props.project.originalName);
  return (
    <>
      <ol>
        <For each={props.project.steps.filter((step) => step.outcome === 'fail')}>
          {(step) => (
            <li>
              {step.action} · <strong class={`dsp-${step.outcome}`}>{step.outcome.toUpperCase()}</strong>
              <Show when={step.error}>{(reason) => <p>{reason()}</p>}</Show>
            </li>
          )}
        </For>
      </ol>
      <p>
        {props.project.testSlot >= 0
          ? `Test project saved in ${projectLabel(props.project.testSlot, props.project.testName)}: delete it when done.`
          : 'The test project was discarded.'}
      </p>
      <Show
        when={props.project.restoration.outcome === 'fail'}
        fallback={<p>Your project {original()} is loaded again.</p>}
      >
        <p role="alert" class="dsp-fail">
          Did not load your project ({original()}). Load it on the device. {props.project.restoration.error}
        </p>
      </Show>
    </>
  );
}
