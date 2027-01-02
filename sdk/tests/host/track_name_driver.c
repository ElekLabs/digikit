/* Host driver of <dk/core/track_name.h>: the arguments are pairs of a track number and its name (sdk/gen/track-names.json); a device shows
 * capitals. Returns the number of the first pair that differs. */
#include <dk/core/track_name.h>

#include <ctype.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv)
{
    for (int i = 1; i + 1 < argc; i += 2) {
        char name[DK_TRACK_NAME_BYTES], want[DK_TRACK_NAME_BYTES] = {0};
        dk_track_name(name, sizeof name, (uint32_t)atoi(argv[i]));
        for (size_t c = 0; c + 1 < sizeof want && argv[i + 1][c]; c++)
            want[c] = (char)toupper((unsigned char)argv[i + 1][c]);
        if (strcmp(name, want) != 0)
            return (i + 1) / 2;
    }
    return argc > 1 ? 0 : 127;
}
