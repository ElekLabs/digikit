import type { JSX } from 'solid-js';

/** One name and value of the Metrics view: one item of its `dl`, so the grid's columns (performance-panel.css) never split the two. */
export default function Reading(props: { name: string; title?: string; warn?: boolean; children: JSX.Element }) {
  return (
    <div>
      <dt title={props.title}>{props.name}</dt>
      <dd classList={{ warn: props.warn ?? false }}>{props.children}</dd>
    </div>
  );
}
