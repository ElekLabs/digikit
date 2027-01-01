/* knob_rows: see knob_rows.h. */
#include "knob_rows.h"

void knob_rows_of(knob_rows *rows, const knob_list *list, uint32_t only)
{
    rows->count = 0;
    rows->knobs = 0;
    for (uint32_t track = 0; track < KNOB_ROWS_TRACKS; track++) {
        if (only && only != track + 1u)
            continue;
        int headed = rows->knobs == 0;
        for (int i = 0; i < list->count; i++) {
            if (list->knobs[i].track != track)
                continue;
            if (!headed) {
                rows->row[rows->count++] = (int8_t)(-1 - (int)track);
                headed = 1;
            }
            rows->row[rows->count++] = (int8_t)i;
            rows->knobs++;
        }
    }
}

int knob_rows_knob(const knob_rows *rows, uint32_t row)
{
    return row < rows->count && rows->row[row] >= 0 ? rows->row[row] : -1;
}

uint32_t knob_rows_heading(const knob_rows *rows, uint32_t row)
{
    return row < rows->count && rows->row[row] < 0 ? (uint32_t)(-1 - rows->row[row]) : 0;
}

uint32_t knob_rows_position(const knob_rows *rows, uint32_t row)
{
    uint32_t n = 0;
    for (uint32_t i = 0; i < row && i < rows->count; i++)
        n += rows->row[i] >= 0;
    return n;
}

int knob_rows_row(const knob_rows *rows, int at)
{
    for (uint32_t i = 0; i < rows->count; i++)
        if (rows->row[i] == at)
            return (int)i;
    return -1;
}

uint32_t knob_rows_tracks(const knob_list *list)
{
    uint32_t tracks = 0;
    for (int i = 0; i < list->count; i++)
        tracks |= 1u << (list->knobs[i].track % KNOB_ROWS_TRACKS);
    return tracks;
}
