import type { ScriptVm } from '@digi/script-lang';
import { createEffect, createMemo, onCleanup, onMount } from 'solid-js';
import type { Clock } from '../clock';
import Problems from './Problems';
import ScriptPreview from './ScriptPreview';
import { CodeView } from './code-view';
import { editorDiagnostics } from './editor-diagnostics';
import { EXAMPLE } from './example';
import { PreviewSettings } from './preview-settings';
import { ScriptCheck } from './script-check';
import './script-editor.css';

/** The script, its errors and its preview. Tests supply the clock and the interpreter. */
export default function ScriptEditor(props: { clock: Clock; interpreter: () => Promise<ScriptVm> }) {
  // oxlint-disable-next-line solid/reactivity -- the clock does not change
  const check = new ScriptCheck(props.clock);
  const settings = new PreviewSettings();
  let parent!: HTMLDivElement;
  let code: CodeView | undefined;
  let length = EXAMPLE.length;

  const problems = createMemo(() => editorDiagnostics(check.result().diagnostics, length));

  onMount(() => {
    code = new CodeView(parent, EXAMPLE, 'Script', (text) => {
      length = text.length;
      check.edit(text);
    });
    check.check(EXAMPLE);
    createEffect(() => code?.mark(problems()));
  });
  onCleanup(() => {
    check.close();
    code?.close();
  });

  return (
    <div class="mt-script">
      <div class="mt-write">
        <p class="mt-hint">
          The page does not save your script. If you leave the page, you lose the script. You cannot send a script to a
          device yet.
        </p>
        <div ref={parent} />
        <Problems problems={problems()} onGoTo={(at) => code?.goTo(at)} />
      </div>
      <ScriptPreview
        script={check.result().script}
        old={check.result().old}
        settings={settings}
        clock={props.clock}
        interpreter={props.interpreter}
      />
    </div>
  );
}
