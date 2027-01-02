/* Host driver of <dk/core/track_name.h>: the arguments are triples of a device's track count, a track number and its name
 * (sdk/gen/track-names.json); a device shows capitals. Returns the number of the first triple that differs. */
#include <dk/core/track_name.h>

#include <ctype.h>
#include <stdlib.h>
#include <string.h>

static uint32_t tracks;

uint32_t dk_device_track_count(void)
{
    return tracks;
}

int main(int argc, char **argv)
{
    for (int i = 1; i + 2 < argc; i += 3) {
        char name[DK_TRACK_NAME_BYTES], want[DK_TRACK_NAME_BYTES] = {0};
        tracks = (uint32_t)atoi(argv[i]);
        dk_track_name(name, sizeof name, (uint32_t)atoi(argv[i + 1]));
        for (size_t c = 0; c + 1 < sizeof want && argv[i + 2][c]; c++)
            want[c] = (char)toupper((unsigned char)argv[i + 2][c]);
        if (strcmp(name, want) != 0)
            return (i + 2) / 3;
    }
    return argc > 1 ? 0 : 127;
}
