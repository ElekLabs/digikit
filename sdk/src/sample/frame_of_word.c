/* `dk_frame_window_frame_of_word` (<dk/ui/controls/sample_viewport.h>). The rule is <dk/peer/frame_of_word.h>. */
#include <dk/peer/frame_of_word.h>
#include <dk/ui/controls/sample_viewport.h>

uint32_t dk_frame_window_frame_of_word(uint32_t frames, uint32_t word)
{
    return dk_frame_of_word_inline(frames, word);
}
