import { Button, TextInput } from '@digi/module-ui/ui';
import { TEMPO } from './preview-settings';

/** The pass with its previous and next buttons, the Play or Stop button and the tempo. */
export default function Transport(props: {
  /** from 1 */
  pass: number;
  playing: boolean;
  /** false when there is no pass to show or to play */
  ready: boolean;
  tempo: number;
  /** -1 for the previous pass, 1 for the next one */
  onPass: (by: number) => void;
  onPlay: () => void;
  onStop: () => void;
  onTempo: (tempo: number) => void;
}) {
  return (
    <div class="mt-transport">
      <span class="mt-pass-choice">
        <Button aria-label="Previous pass" disabled={props.playing || props.pass === 1} onClick={() => props.onPass(-1)}>
          ‹
        </Button>
        <span class="mt-transport-pass" title="One run through the track">
          Pass {props.pass}
        </span>
        <Button aria-label="Next pass" disabled={props.playing || !props.ready} onClick={() => props.onPass(1)}>
          ›
        </Button>
      </span>
      <Button
        class="mt-play"
        disabled={!props.playing && !props.ready}
        onClick={() => (props.playing ? props.onStop() : props.onPlay())}
      >
        {props.playing ? 'Stop' : 'Play'}
      </Button>
      <span class="mt-tempo">
        <TextInput
          narrow
          type="number"
          aria-label="Tempo"
          min={TEMPO.min}
          max={TEMPO.max}
          value={props.tempo}
          onChange={(event) => {
            props.onTempo(event.currentTarget.valueAsNumber);
            // the field shows the limited value
            event.currentTarget.value = String(props.tempo);
          }}
        />
        BPM
      </span>
    </div>
  );
}
