import type { ScriptVm } from '@digi/script-lang';
import { createEffect, createMemo, onCleanup, onMount } from 'solid-js';
import type { Clock } from '../clock';
import { Asking } from './AskFirst';
import ExampleChoice from './ExampleChoice';
import Problems from './Problems';
import ScriptFiles, { type Saving } from './ScriptFiles';
import ScriptPreview from './ScriptPreview';
import { CodeView } from './code-view';
import { editorDiagnostics } from './editor-diagnostics';
import { EXAMPLES } from './examples';
import { PreviewSettings } from './preview-settings';
import { ScriptDraft } from './script-draft';
import { ScriptCheck } from './script-check';
import './script-editor.css';

/** The script, its errors, its saved versions and its preview. Tests supply the clock and the interpreter. */
export default function ScriptEditor(props: { clock: Clock; interpreter: () => Promise<ScriptVm>; saving: Saving }) {
  // oxlint-disable-next-line solid/reactivity -- the clock does not change
  const check = new ScriptCheck(props.clock);
  const settings = new PreviewSettings();
  let parent!: HTMLDivElement;
  let code: CodeView | undefined;
  const first = EXAMPLES[0].text;
  const draft = new ScriptDraft(first);
  const asking = new Asking();
  let length = first.length;

  const problems = createMemo(() => editorDiagnostics(check.result().diagnostics, length));

  onMount(() => {
    code = new CodeView(parent, first, 'Script', (text) => {
      length = text.length;
      draft.edit(text);
      check.edit(text);
    });
    check.check(first);
    createEffect(() => code?.mark(problems()));
  });
  onCleanup(() => {
    check.close();
    code?.close();
  });

  return (
    <div class="mt-script">
      <div class="mt-write">
        <ExampleChoice
          asking={asking}
          changed={draft.changed()}
          onChoose={(text) => {
            draft.startFrom(text);
            code?.replace(text);
          }}
        />
        <div ref={parent} />
        <Problems problems={problems()} onGoTo={(at) => code?.goTo(at)} />
        <ScriptFiles
          {...props.saving}
          draft={draft}
          asking={asking}
          errors={check.result().diagnostics.some((d) => d.severity === 'error')}
          onOpen={(text) => code?.replace(text)}
        />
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
