/* See fake-card.h. The harness links it into each driver that links the generators. */
#include <dirent.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>

#include <dk/core/log.h>
#include <dk/platform/files.h>
#include <dk/runtime/gen/imports.h>

#include "fake-card.h"

const char *fake_card_folder;
int32_t fake_card_list_result;
int32_t fake_card_read_result;
uint32_t fake_card_reads;
uint32_t fake_card_blocks;
int32_t fake_card_poll_result;
const char *fake_card_twin;

static DIR *listing;
static uint32_t ticket;
static char listed[160];
static int twin_listed;

/* A driver that counts log lines has its own (fake-log.h). */
__attribute__((weak)) void dk_log(uint32_t level, const char *msg, uint32_t value)
{
    (void)level;
    (void)msg;
    (void)value;
}

void *dk_alloc(uint32_t size)
{
    ++fake_card_blocks;
    return malloc(size);
}

void dk_free(void *p)
{
    if (p)
        --fake_card_blocks;
    free(p);
}

int32_t dk_files_open(dk_module_ctx *ctx, dk_files **out)
{
    (void)ctx;
    *out = (dk_files *)1;
    return 0;
}

static void end_listing(void)
{
    if (listing)
        closedir(listing);
    listing = 0;
}

int32_t dk_files_list(dk_files *f, uint32_t root, const char *path, dk_files_event_fn *notify,
                      void *arg)
{
    (void)f;
    (void)root;
    (void)notify;
    (void)arg;
    if (fake_card_list_result)
        return fake_card_list_result;
    end_listing();
    snprintf(listed, sizeof listed, "%s", path);
    if (fake_card_folder)
        listing = opendir(fake_card_folder);
    twin_listed = 0;
    return (int32_t)++ticket;
}

int32_t dk_files_cancel(dk_files *f, uint32_t t)
{
    (void)f;
    (void)t;
    end_listing();
    return 0;
}

static void host_path(const char *name, char out[512])
{
    snprintf(out, 512, "%s/%s", fake_card_folder, name);
}

/* A name that does not fit ends the listing with an error. */
static int32_t put_path(dk_file_entry *e, const char *name)
{
    const int n = snprintf((char *)e->path, sizeof e->path, "%s/%s", listed, name);
    return n >= 0 && (size_t)n < sizeof e->path ? DK_FILES_ROW : DK_E_TOO_BIG;
}

int32_t dk_files_poll(dk_files *f, uint32_t t, void *out, uint32_t capacity)
{
    (void)f;
    (void)capacity;
    if (fake_card_poll_result)
        return fake_card_poll_result;
    if (t != ticket || !listing)
        return DK_E_NOT_FOUND;
    if (fake_card_twin && !twin_listed) {
        dk_file_entry *e = out;
        memset(e, 0, sizeof *e);
        e->kind = DK_FILE_FILE;
        e->size_bytes = 1;
        twin_listed = 1;
        return put_path(e, fake_card_twin);
    }
    const struct dirent *d;
    do
        d = readdir(listing);
    while (d && d->d_name[0] == '.');
    if (!d) {
        end_listing();
        return DK_FILES_END;
    }
    char path[512];
    struct stat st = {0};
    host_path(d->d_name, path);
    (void)stat(path, &st);
    dk_file_entry *e = out;
    memset(e, 0, sizeof *e);
    e->kind = DK_FILE_FILE;
    e->flags = DK_FILE_SIZE_VALID;
    e->size_bytes = (uint32_t)st.st_size;
    return put_path(e, d->d_name);
}

int32_t dk_files_read(dk_files *files, const char *path, void *buf, uint32_t cap)
{
    (void)files;
    ++fake_card_reads;
    if (fake_card_read_result)
        return fake_card_read_result;
    const char *leaf = strrchr(path, '/');
    char host[512];
    host_path(leaf ? leaf + 1 : path, host);
    FILE *in = fake_card_folder ? fopen(host, "rb") : 0;
    if (!in)
        return DK_E_NOT_FOUND;
    const size_t n = fread(buf, 1, cap, in);
    const int more = fgetc(in) != EOF;
    fclose(in);
    return more ? DK_E_TOO_BIG : (int32_t)n;
}
