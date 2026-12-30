/** The editor's style. It uses the colours of the selected palette. */
import { EditorView } from '@codemirror/view';

const box = {
  border: '1px solid var(--line-2)',
  borderRadius: 'var(--r-s, 8px)',
  background: 'var(--panel)',
  color: 'var(--ink)',
  boxShadow: '0 6px 20px var(--popover-shadow)',
};

export const codeTheme = EditorView.theme(
  {
    '&': {
      border: '1px solid var(--line-2)',
      borderRadius: 'var(--r-s, 8px)',
      background: 'var(--panel)',
      color: 'var(--ink)',
      fontSize: '13px',
    },
    '&.cm-focused': { outline: '2px solid var(--action)', outlineOffset: '1px' },
    '.cm-scroller': { fontFamily: 'var(--font-mono)', lineHeight: '1.55', minHeight: '22rem', maxHeight: '60vh' },
    '.cm-content': { caretColor: 'var(--ink)', padding: '8px 0' },
    '.cm-cursor': { borderLeftColor: 'var(--ink)' },
    '.cm-gutters': { background: 'var(--panel)', border: 'none', color: 'var(--ink-3)' },
    '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, ::selection': {
      background: 'color-mix(in srgb, var(--action) 30%, transparent)',
    },
    '.cm-matchingBracket, &.cm-focused .cm-matchingBracket': {
      background: 'var(--panel-3)',
      outline: '1px solid var(--line-2)',
    },
    '.cm-tooltip': box,
    '.cm-tooltip.cm-tooltip-autocomplete > ul': {
      fontFamily: 'var(--font-mono)',
      maxHeight: '14rem',
      // leaves room for the help text in a narrow window
      minWidth: '10rem',
    },
    '.cm-tooltip.cm-tooltip-autocomplete > ul > li': { padding: '2px 8px' },
    '.cm-tooltip-autocomplete ul li[aria-selected]': { background: 'var(--control-selected)', color: 'var(--ink)' },
    '.cm-completionDetail': { display: 'none' },
    '.cm-completionInfo': { padding: '6px 10px', width: 'max-content', maxWidth: '14rem' },
    '.mt-help': { display: 'grid', gap: '4px', padding: '6px 10px', maxWidth: '22rem' },
    '.cm-completionInfo .mt-help': { padding: '0' },
    '.mt-help code': { fontFamily: 'var(--font-mono)', color: 'var(--ink)' },
    '.mt-help span': { color: 'var(--ink-2)' },
    '.cm-diagnostic': { padding: '4px 10px' },
    '.cm-diagnostic-error': { borderLeft: '3px solid var(--bad)' },
    '.cm-diagnostic-warning': { borderLeft: '3px solid var(--warn)' },
    '.cm-lintRange-error': { backgroundImage: 'none', textDecoration: 'underline wavy var(--bad) 1px', textUnderlineOffset: '3px' },
    '.cm-lintRange-warning': { backgroundImage: 'none', textDecoration: 'underline wavy var(--warn) 1px', textUnderlineOffset: '3px' },
  },
  { dark: true },
);
