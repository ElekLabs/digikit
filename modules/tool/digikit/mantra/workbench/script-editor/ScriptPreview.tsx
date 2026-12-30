import type { ScriptVm } from '@digi/script-lang';
import { ErrorLine } from '@digi/module-ui/ui';
import { Show, createEffect, createMemo, onCleanup } from 'solid-js';
import type { Clock } from '../clock';
import PreviewSliders from './PreviewSliders';
import StepSequencer from './StepSequencer';
import Transport from './Transport';
import type { PreviewSettings } from './preview-settings';
import type { Script } from './script-check';
import { ScriptRun } from './script-run';
import { shownSteps } from './shown-steps';

/** The sliders, the pass controls and the step sequencer. */
export default function ScriptPreview(props: {
  script: Script | undefined;
  old: boolean;
  settings: PreviewSettings;
  clock: Clock;
  interpreter: () => Promise<ScriptVm>;
}) {
  // oxlint-disable-next-line solid/reactivity -- the settings object does not change
  const settings = props.settings;
  // oxlint-disable-next-line solid/reactivity -- the clock and the interpreter do not change
  const run = new ScriptRun(props.clock, () => settings.tempo(), props.interpreter);
  onCleanup(() => run.close());
  // a failed compile keeps the script, so it starts no new run
  const script = createMemo(() => props.script);
  createEffect(() =>
    run.use(script(), {
      length: settings.length(),
      trigs: settings.trigs(),
      params: script()?.params.map((param) => settings.value(param)) ?? [],
    }),
  );
  const steps = createMemo(() => shownSteps(run.pass(), settings.length(), settings.trigs()));
  const note = () => {
    if (!run.pass()) {
      if (run.failure()) return '';
      return props.script ? 'Starting the preview…' : 'The preview shows when the script has no errors.';
    }
    if (props.old) return 'Old preview. It shows the last script without errors.';
    return run.position() ? 'A change takes effect at the next pass.' : '';
  };

  return (
    <section class="mt-preview" aria-labelledby="mt-preview-title">
      <h3 class="mt-title" id="mt-preview-title">
        Preview
      </h3>
      <p class="mt-hint">A script chooses which of your trigs play. It cannot add notes.</p>
      <PreviewSliders params={props.script?.params ?? []} settings={settings} />
      <Transport
        pass={run.number() + 1}
        playing={!!run.position()}
        ready={!!run.pass()}
        tempo={settings.tempo()}
        onPass={(by) => run.choose(by)}
        onPlay={() => run.play()}
        onStop={() => run.stop()}
        onTempo={(tempo) => settings.setTempo(tempo)}
      />
      <StepSequencer
        steps={steps()}
        old={props.old}
        at={run.position()?.step}
        onToggle={(step) => settings.toggle(step)}
      />
      <p class="mt-hint">
        The preview makes no sound. <span role="status">{note()}</span>
      </p>
      <Show when={run.failure()}>{(failure) => <ErrorLine message={failure()} />}</Show>
    </section>
  );
}
