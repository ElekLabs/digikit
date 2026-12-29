import { For, Show, createSignal, type JSX } from 'solid-js';
import type { Cpu } from '@digi/dk-session/dkprof';
import AddressLink from '../address/AddressLink';
import { addressText } from '../address/address-text';
import { fmtPct, hotspotAddress, type Hotspot } from './hotspots';

export default function HotspotTable(props: {
  title: string;
  cpu: Cpu;
  /** The stock hash of the firmware the samples were taken in. */
  release?: string;
  rows: Hotspot[];
  openReview?(path: string, sha256: string, entry: number, from?: HTMLElement): Promise<void>;
}): JSX.Element {
  const [error, setError] = createSignal('');
  /** The catalog's page of a row, for a function the firmware database has no page of. */
  function review(row: Hotspot) {
    const link = row.review;
    const openReview = props.openReview;
    if (!link?.url || !openReview) return;
    return {
      title: 'Open function in firmware catalog',
      open(from: HTMLElement) {
        setError('');
        openReview(link.path, link.sha256, link.entry, from).catch((err: unknown) => setError(String(err)));
      },
    };
  }
  const address = (row: Hotspot) => hotspotAddress(row, props.cpu, props.release);
  return (
    <div class="cf-paths" role="table" aria-label={props.title}>
      <div class="cf-row head" role="row">
        <span class="name">{props.title} by samples</span>
        <span class="mono">share</span>
      </div>
      <For each={props.rows}>
        {(row) => (
          <div class="cf-row" role="row">
            <Show
              when={row.module_entry !== undefined && row.entry !== undefined}
              fallback={
                <span class="name">
                  <AddressLink address={address(row)} fallback={review(row)} />
                </span>
              }
            >
              <details class="name">
                <summary title={addressText(address(row))}>{addressText(address(row))}</summary>
                <div>
                  <AddressLink address={address(row)} />
                </div>
                <div>{row.owner}</div>
                <div>
                  Entry 0x{row.entry!.toString(16)} · module offset 0x{row.module_entry!.toString(16)}
                </div>
                <div>
                  {row.weight} {row.unit ?? 'samples'}
                </div>
              </details>
            </Show>
            <span class="mono">{fmtPct(row.share)}</span>
          </div>
        )}
      </For>
      <Show when={error()}>
        <p class="err" role="alert">
          {error()}
        </p>
      </Show>
    </div>
  );
}
