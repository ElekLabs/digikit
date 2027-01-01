/** The card writes that a case of a card rig may not make. What a scenario does (`uploads`, `savesLibrary`) widens the areas, and the two combine. */

/** The sectors of one card as the write watch sorts them (`SafetyReport.overlays`). */
export interface CardWrites {
  invalid_store: number[];
  invalid_low: number[];
  /** Neither the module store nor the firmware project sectors. */
  outsideStore: number[];
}

export interface CardScenario {
  /** Uploads write the module store. */
  uploads: boolean;
  /** The sector ranges (`[lo, hi)`) of the firmware's sound and kit library when the scenario saves to it, else none. */
  library: readonly (readonly [number, number])[];
}

/** The sectors that were written and may not be: in the module store and outside it. */
export function strayWrites(card: CardWrites, scenario: CardScenario): { inStore: number[]; outside: number[] } {
  const notLibrary = (s: number) => !scenario.library.some(([lo, hi]) => lo <= s && s < hi);
  return scenario.uploads
    ? { inStore: [], outside: card.outsideStore.filter(notLibrary) }
    : { inStore: card.invalid_store, outside: card.invalid_low.filter(notLibrary) };
}
