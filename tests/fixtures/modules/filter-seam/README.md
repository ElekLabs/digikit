# test/filter-seam

A hardware check of the filter seam of [finding 252](../../../../docs/findings/252-filter-seam-by-handler-table.md). Not product code and not for
merging. While knob ON of its effect page (FUNC+MOD, after the five stock pages) is 50 or more, every track whose filter is Lowpass 4 plays
unfiltered at half level. It borrows the `fx_send` slot for one block at a time, so the stock words come back by themselves when the effect stops.

```sh
mise run module:build -- tests/fixtures/modules/filter-seam
dist/patchkit/patchkit --root . pack test/filter-seam --device dt2 -o out/device-session/filter/dt2/filter-seam.dkm
```
