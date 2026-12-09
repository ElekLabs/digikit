# 194: the sequencer's transport words (DT2 1.17, DN2 1.12)

Status: the idle gate (`Engine` idle gate, docs/CONTROL.md "Idle gate") needs a ColdFire word that says the sequencer plays.

## The words **[D]**

`FUN_400d688a` on DT2 1.17 is `return _DAT_43164f94 | _DAT_43165010;` (`move.l; or.l; rts`): the transport state, 0 stopped,
1 playing (set by the start routine, finding 19), 2 stopping (`FUN_400d7466` sets both to 2 and the per-track words
`0x43164fa0..0x43164fdf` with them). `FUN_400d6722` is the reset that zeroes both. Twelve callers, among them
`TrackSwapMenuView::vfunc_2`/`vfunc_4` and the main-OS task (`FUN_400337ba`): the menus refuse an action while it is non-zero.

DN2 1.12 has no function hash match for the reset, but the getter matches by shape: `FUN_400d86c0` is
`return _DAT_42c5b918 | _DAT_42c5b994;` with the same `move.l; or.l; rts`, the words 0x7c apart as on DT2
(0x43164f94 / 0x43165010), and 11 callers including `NoteEditorMenuView::vfunc_2`, `TrackSwapMenuView::vfunc_2`/`vfunc_4`.

| Image | Words |
| --- | --- |
| DT2 1.17 | `0x43164f94`, `0x43165010` |
| DN2 1.12 | `0x42c5b918`, `0x42c5b994` |

They are `transport_words` of the `[[firmware]]` table in `devices/digitakt-ii.toml` and `devices/digitone-ii.toml`.
The behaviour is checked on the booted images (DT2 1.17 and DN2 1.12) by `tests/regression/dt2/idle-pause.test.ts`: the gate
stays awake for five holds of quiet while PLAY runs and sleeps after STOP, so the words read non-zero while the sequencer plays and
zero once stopped on both. A second agent has not checked the addresses against the image bytes, so none of it is marked **[V]**.
