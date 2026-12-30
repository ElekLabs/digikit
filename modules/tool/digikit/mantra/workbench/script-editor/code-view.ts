/** The CodeMirror editor of the script. */
import { autocompletion, completionKeymap, type CompletionContext } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
import { bracketMatching, indentOnInput, indentUnit } from '@codemirror/language';
import { lintKeymap, setDiagnostics } from '@codemirror/lint';
import { EditorState } from '@codemirror/state';
import { EditorView, drawSelection, hoverTooltip, keymap, lineNumbers, tooltips } from '@codemirror/view';
import { codeTheme } from './code-theme';
import { completionsAt } from './completions';
import type { EditorDiagnostic } from './editor-diagnostics';
import { highlighting } from './highlight';
import { helpAt } from './hover-help';

function helpBox(title: string | undefined, help: string | undefined): HTMLElement {
  const box = document.createElement('div');
  box.className = 'mt-help';
  for (const [tag, text] of [['code', title], ['span', help]] as const) {
    if (!text) continue;
    const line = box.appendChild(document.createElement(tag));
    line.textContent = text;
  }
  return box;
}

function complete(context: CompletionContext) {
  const found = completionsAt(context.state.doc.toString(), context.pos, context.explicit);
  if (!found) return null;
  return {
    from: found.from,
    validFor: /^\w*$/,
    options: found.options.map((option) => ({
      label: option.label,
      type: option.kind,
      info: option.detail || option.help ? () => helpBox(option.detail, option.help) : undefined,
    })),
  };
}

const hover = hoverTooltip((view, at) => {
  const found = helpAt(view.state.doc.toString(), at);
  if (!found) return null;
  return { pos: found.from, end: found.to, above: true, create: () => ({ dom: helpBox(found.title, found.help) }) };
});

export class CodeView {
  readonly #view: EditorView;

  constructor(parent: HTMLElement, text: string, label: string, onEdit: (text: string) => void) {
    this.#view = new EditorView({
      parent,
      state: EditorState.create({
        doc: text,
        extensions: [
          lineNumbers(),
          history(),
          drawSelection(),
          indentOnInput(),
          bracketMatching(),
          indentUnit.of('  '),
          highlighting,
          codeTheme,
          autocompletion({ override: [complete] }),
          hover,
          // keeps help boxes off the sidebar
          tooltips({
            tooltipSpace: (view) => {
              const { left, right } = view.dom.getBoundingClientRect();
              return { left, right, top: 0, bottom: view.dom.ownerDocument.documentElement.clientHeight };
            },
          }),
          // no Tab binding, so that Tab moves the focus out of the editor
          keymap.of([...completionKeymap, ...lintKeymap, ...historyKeymap, ...defaultKeymap]),
          EditorView.contentAttributes.of({ 'aria-label': label }),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) onEdit(update.state.doc.toString());
          }),
        ],
      }),
    });
  }

  text(): string {
    return this.#view.state.doc.toString();
  }

  /** Replaces the whole text. Undo brings the old text back. */
  replace(text: string): void {
    this.#view.dispatch({ changes: { from: 0, to: this.#view.state.doc.length, insert: text }, selection: { anchor: 0 }, scrollIntoView: true });
  }

  mark(diagnostics: readonly EditorDiagnostic[]): void {
    // the diagnostics can be older than the text, so skip those after its end
    const length = this.#view.state.doc.length;
    this.#view.dispatch(
      setDiagnostics(
        this.#view.state,
        diagnostics.filter((d) => d.to <= length),
      ),
    );
  }

  goTo(at: number): void {
    const anchor = Math.min(at, this.#view.state.doc.length);
    this.#view.dispatch({ selection: { anchor }, scrollIntoView: true });
    this.#view.focus();
  }

  close(): void {
    this.#view.destroy();
  }
}
