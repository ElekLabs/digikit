/* dk_glyph_frame_at picks the frame the golden table says (sdk/tests/glyph/frame-at.golden, the same table services/bitmap checks its Shape::frame against).
   Usage: frame_at GOLDEN_FILE. */
#include <stdio.h>
#include <stdlib.h>
#include <dk/design/glyph.h>

int main(int argc, char **argv)
{
    char line[1024];
    int rows = 0;
    FILE *f;
    if (argc < 2 || !(f = fopen(argv[1], "r"))) {
        fprintf(stderr, "frame_at: no golden file\n");
        return 2;
    }
    while (fgets(line, sizeof line, f)) {
        long v[7], n = 0;
        uint16_t map[64];
        uint16_t count = 0;
        char *p = line, *end;
        dk_glyph g = {0};
        if (line[0] == '#' || line[0] == '\n')
            continue;
        for (; n < 7; n++) {
            v[n] = strtol(p, &end, 10);
            p = end;
        }
        while (*p == ' ' && count < 64) {
            map[count++] = (uint16_t)strtol(p, &end, 10);
            p = end;
        }
        g.kind = (uint8_t)v[0];
        g.frame_count = (uint16_t)v[1];
        g.state_count = (uint16_t)v[2];
        g.value_count = count;
        g.value_map = count ? map : 0;
        if (dk_glyph_frame_at(&g, (int32_t)v[5], (int32_t)v[3], (int32_t)v[4]) != (uint32_t)v[6]) {
            fprintf(stderr, "frame_at: row %d: kind %ld value %ld in %ld..%ld gave %u, want %ld\n",
                    rows, v[0], v[5], v[3], v[4],
                    dk_glyph_frame_at(&g, (int32_t)v[5], (int32_t)v[3], (int32_t)v[4]), v[6]);
            return 1;
        }
        rows++;
    }
    fclose(f);
    if (rows < 100) {
        fprintf(stderr, "frame_at: only %d rows\n", rows);
        return 1;
    }
    return 0;
}
