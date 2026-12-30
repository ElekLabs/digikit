/* <dk/sample/loop_piece.h> */
#include <dk/sample/loop_piece.h>

dk_loop_piece dk_loop_piece_of(const dk_loop_input *in)
{
    dk_loop_piece piece;
    uint32_t first = in->loop <= in->start || in->loop >= in->end ? in->start : in->loop;
    if (in->end - first < in->least)
        first = in->end - in->start > in->least ? in->end - in->least : in->start;
    /* half * amount / DK_LOOP_FADE_MAX without a product past 32 bits */
    uint32_t half = (in->end - first) / 2,
             amount = in->amount < DK_LOOP_FADE_MAX ? in->amount : DK_LOOP_FADE_MAX;
    uint32_t fade =
        half / DK_LOOP_FADE_MAX * amount + half % DK_LOOP_FADE_MAX * amount / DK_LOOP_FADE_MAX;
    uint32_t beside = in->reverse ? in->frames - in->end : first;
    piece.first = first;
    piece.end = in->end;
    piece.fade = fade < beside ? fade : beside;
    piece.in_first = in->reverse ? in->end : first - piece.fade;
    piece.out_first = in->reverse ? first : in->end - piece.fade;
    return piece;
}
