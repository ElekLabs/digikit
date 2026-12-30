import { statusMark, type Status } from './result.ts';

export default function StatusBadge(props: { status: Status; text?: string }) {
  return (
    <span class={`dr-status dr-${props.status}`}>
      <span aria-hidden="true">{statusMark[props.status].symbol}</span> {props.text ?? statusMark[props.status].word}
    </span>
  );
}
