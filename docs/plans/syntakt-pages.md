# Syntakt shot pages (plan, 2026-12-15)

Goal: the shot's extra pages work on the Syntakt as on DT2 and DN2: the "controls" overlay (`DK_PAGE_STOCK_OVERLAY`) and the "SHOT WAVE" page (`DK_PAGE_WIDE_CANVAS`). Today neither shows on the Syntakt: `page_rows = 0`, and the machines service keeps native pages only where the device supports them.

## Decisions

- Milestone 1 (overlay) needs no page-vector change: it draws over the stock SRC view. Done.
- Milestone 2 (wave page) changes the stock page vector. Em decides whether to start it.
- Page logic stays in the machines service; the patch only gives the stock view a second page and our codes for it.

## Evidence (st 1.42)

- [read] Stock has no page-count or descriptor function. The main-screen builder 0x400351fa builds the SYN page once with `SourcePageView::ctor(vec{6}, view 0x14)` from DAT_401c8268 (count 1).
- [read] `ParameterPageView::ctor` 0x4003a472 copies the vector with exact capacity (1), stores begin/end at +0x7c/+0x80, the current page at +0x90 and the view id at +0x88.
- [read] Paging is generic in `ParameterPageView::vfunc_2` 0x4003bc74: the own key advances +0x90 modulo count; keys 0xe/0xf step when count >= 2.
- [read] Knob codes come from `SourcePageView::vfunc_47` 0x40044c54 via FUN_4007ba62 (44-byte stride, table 0x41b9fc0c) and ignore the page index. Paint 0x40030b84 is shared with `MachineParameterPageView`.
- [C] The 132-byte per-type table at 0x4022b390 (FUN_400a6598) is a mute-destination list, not a page map. [Finding 177](../findings/177-syntakt-machine-registration.md) is corrected.

## Phases

| Phase | Content | Effort | Confidence |
| --- | --- | --- | --- |
| 1 Overlay page | Done on `feat/st-native-overlay` (d4e2430de; PR after #1126 merges). st anchors `cf.page.fn.source_draw` 0x40030b84, `cf.machine.fn.current_track_type` 0x40030622, `cf.page.data.native_font_operand` 0x4003a340. `source_draw` hook on st draws the overlay only on the SRC view (vtable slot-2 check). The machines-service gate already allowed overlay-only pages without page rows. Emulated st device runs green (overlay, smp-turn, smp-click). Hardware look pending | done | high |
| 2 Wave page | Not started. Patch the builder's 1-entry page vector to 2 entries in expansion memory (capacity must grow, else a heap overrun); a count cut back to 1 for stock machine types; a `source_code` hook on 0x40044c54 so page 2 has its own codes; st `machine_type` and `track_sound` anchors | 3 to 4 days, plus 2 to 3 days anchors, tests and proof | about 60% |

Payoff: the shot's full UI on Syntakt, and the generic way for later modules to add pages there. Confidence is limited by the risks below.

## Risks (phase 2)

- [read] P-lock and copy-paste on page 2 reuse the page-0 codes, because `vfunc_47` ignores the page index; the hook must cover every reader of the code.
- [infer] Other readers of the vector length may exist (save, copy, display of the page marker).
- [infer] The st reader of the machine type is unverified.

## Open question for Em

Start phase 2? Payoff is moderate (one page on one device) and confidence about 60%; the alternative is to stop at the overlay.
