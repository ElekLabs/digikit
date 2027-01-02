/* What a user does to the card folder of fake-card.h, with the compiled scripts of the test.
 * argv[1] is the folder of the fixtures, argv[2] an empty work folder. Include it once. */
#ifndef FAKE_CARD_FILES_H
#define FAKE_CARD_FILES_H
#include <assert.h>
#include <stdio.h>
#include <unistd.h>

#include "fake-card.h"

static const char *fixtures;
static const char *card;

/* Puts the first `bytes` bytes of fixture `from` on the card as `name`. */
static inline void put_bytes(const char *name, const char *from, uint32_t bytes)
{
    char path[512];
    static uint8_t data[4096];
    snprintf(path, sizeof path, "%s/%s", fixtures, from);
    FILE *in = fopen(path, "rb");
    assert(in);
    size_t n = fread(data, 1, sizeof data, in);
    fclose(in);
    if (n > bytes)
        n = bytes;
    snprintf(path, sizeof path, "%s/%s", card, name);
    FILE *out = fopen(path, "wb");
    assert(out && fwrite(data, 1, n, out) == n);
    fclose(out);
}

static inline void put_file(const char *name, const char *from)
{
    put_bytes(name, from, 0xffffffffu);
}

static inline void remove_file(const char *name)
{
    char path[512];
    snprintf(path, sizeof path, "%s/%s", card, name);
    assert(unlink(path) == 0);
}

static inline void open_card(int argc, char **argv)
{
    assert(argc == 3);
    fixtures = argv[1];
    card = argv[2];
    fake_card_folder = card;
}

#endif
