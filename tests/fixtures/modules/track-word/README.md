# test/track-word

The canonical fixture of the track word (`DK_TRACK_WORD_STORE`, `sdk/dsp/contract/dk_track_word.inc`; plan `docs/plans/machine-ui-word.md`): a
silent machine whose render stores `block + 1` (word `DK_IN_W_BLOCK` of `dk_voice_in`) as its track's word. The assembly case resolves its DSP
import `_dk_track_word` against the dyndsp table of each device; the rig case checks the stored word.
