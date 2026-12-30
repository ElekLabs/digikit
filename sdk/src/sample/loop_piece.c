/* <dk/sample/loop_piece.h>. The rule is the inline form of <dk/peer/loop_piece.h>. */
#include <dk/peer/loop_piece.h>

dk_loop_piece dk_loop_piece_of(const dk_loop_input *in)
{
    return dk_loop_piece_inline(in);
}
