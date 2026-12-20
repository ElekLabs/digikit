// The "Train PGO" row of Settings › Performance: runs the one trainer (`wb pgo train`, through Host.pgo) for the chosen target and shows its output.
// The running app keeps the build it started with; the new profile applies to the next build, which `mise run wb` makes.
import { createSignal, For, Show } from 'solid-js';
import { Button, ErrorLine, Select, SettingRow, SettingsMessage } from '@digi/module-ui/ui';
import type { Host } from '@digi/workbench-core/host/host.ts';
import { errorText } from '@digi/error-text';

/** What the row offers; `wb pgo train` validates the choice. */
const TARGETS = [
  { value: 'dn2', label: 'DN2' },
  { value: 'dt2', label: 'DT2' },
  { value: 'both', label: 'Both cores (desktop build)' },
  { value: 'all', label: 'All (DN2, DT2, both cores)' },
] as const;

export const TRAINED_NOTE = 'The running app keeps its old build. Restart `mise run wb` to build with the new profile.';

export default function PgoTrainingSetting(props: { host: Pick<Host, 'pgo'> }) {
  const [target, setTarget] = createSignal<string>(TARGETS[0].value);
  const [running, setRunning] = createSignal(false);
  const [line, setLine] = createSignal('');
  const [result, setResult] = createSignal<{ ok: boolean; text: string } | undefined>();
  const train = async () => {
    const pgo = props.host.pgo;
    if (!pgo || running()) return;
    const chosen = target();
    setRunning(true);
    setResult(undefined);
    setLine('');
    try {
      const status = await pgo.train(chosen, (text) => setLine(text));
      setResult(
        status === 0
          ? { ok: true, text: `Trained the ${chosen} PGO profile. ${TRAINED_NOTE}` }
          : { ok: false, text: `Training the ${chosen} PGO profile failed (exit ${status}).` },
      );
    } catch (error) {
      setResult({ ok: false, text: errorText(error) });
    } finally {
      setRunning(false);
    }
  };
  return (
    <Show when={props.host.pgo}>
      <SettingRow
        as="div"
        label="Train PGO profile"
        description="Builds instrumented binaries, runs the workload and publishes the profile (`wb pgo train`). Takes minutes; a profile that is already current is skipped."
      >
        <Select
          aria-label="Training target"
          value={target()}
          disabled={running()}
          onChange={(event) => setTarget(event.currentTarget.value)}
        >
          <For each={TARGETS}>{(t) => <option value={t.value}>{t.label}</option>}</For>
        </Select>
        <Button variant="primary" disabled={running()} onClick={() => void train()}>
          {running() ? 'Training…' : 'Train'}
        </Button>
      </SettingRow>
      <Show when={running() && line()}>
        <SettingsMessage role="status">{line()}</SettingsMessage>
      </Show>
      <Show when={result()}>
        {(done) => (
          <SettingsMessage role="status">
            <Show when={!done().ok} fallback={done().text}>
              <ErrorLine message={done().text} />
            </Show>
          </SettingsMessage>
        )}
      </Show>
    </Show>
  );
}
