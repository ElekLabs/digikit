# test/page-word

The canonical fixture of the page words (`_dk_page_word`, `sdk/dsp/contract/dk_page_word.inc`; plan `docs/plans/machine-page-words.md`): a
silent machine whose render stores page word 0 of its track as its track word (`DK_TRACK_WORD_STORE`). The assembly case resolves its DSP
import `_dk_page_word` against the dyndsp table of each device; the rig case writes the word (`page_words` on a step) and reads it back.
