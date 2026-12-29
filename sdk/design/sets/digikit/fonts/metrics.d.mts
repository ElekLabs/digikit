/** The types of metrics.mjs, for the TypeScript that imports it. */
export interface Metrics {
  height: number;
  bearing: number;
  spacing: number;
  /** One digit per character from `FIRST` to `LAST`. */
  widths: string;
}
export declare const FIRST: number;
export declare const LAST: number;
export declare const small: Metrics;
export declare const large: Metrics;
export declare const widthOf: (font: Metrics, code: number) => number;
