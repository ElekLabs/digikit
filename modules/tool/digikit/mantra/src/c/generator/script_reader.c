/* script_reader: see script_reader.h. */
#include "script_reader.h"

#include <dk/core/log.h>
#include <dk/core/path.h>
#include <dk/core/text.h>
#include <dk/platform/files.h>
#include <dk/runtime/gen/imports.h>

#include "name_hash.h"
#include "mantra_script.h"
#include "script_name.h"
#include "script_store.h"

/* A folder can hold other files too, so a step takes some entries of the listing. */
#define ENTRIES_PER_STEP 16u
#define FILE_MAX_BYTES (SCRIPT_NAME_MAX + sizeof SAVED_SCRIPT_SUFFIX)
#define PATH_MAX_BYTES (sizeof SCRIPT_FOLDER + FILE_MAX_BYTES)

typedef enum reader_state { IDLE, LISTING, READING } reader_state;

/* A script file of the listing. */
typedef struct found_file {
    char name[SCRIPT_NAME_MAX + 1u];
    uint32_t size;
} found_file;

static struct {
    dk_files *files;
    reader_state state;
    int is_requested;
    int has_failed; /* the last reading */
    uint32_t ticket;
    /* The first files by name. */
    found_file found[SCRIPT_STORE_MAX];
    uint32_t count;
    int has_more;
    uint32_t next; /* the file to read */
    uint32_t revision;
    dk_file_entry entry;
} reader;

void script_reader_init(dk_files *files)
{
    script_store_clear();
    reader.files = files;
    reader.state = IDLE;
    reader.is_requested = 1;
    reader.has_failed = 0;
    reader.revision = 0;
}

void script_reader_request(void)
{
    reader.is_requested = 1;
}

script_reading script_reader_state(void)
{
    if (reader.is_requested || reader.state != IDLE)
        return SCRIPT_READING_RUNS;
    return reader.has_failed ? SCRIPT_READING_FAILED : SCRIPT_READING_COMPLETE;
}

uint32_t script_reader_revision(void)
{
    return reader.revision;
}

/* The end of each reading, also of a failed one. */
static void finish_reading(void)
{
    reader.state = IDLE;
    reader.revision = script_store_hash();
}

static void list_failed(int32_t status)
{
    dk_log(DK_LOG_WARN, "mantra scripts not read", (uint32_t)status);
    reader.has_failed = 1;
    finish_reading();
}

static void start_listing(void)
{
    if (reader.state == LISTING)
        (void)dk_files_cancel(reader.files, reader.ticket);
    const int32_t ticket = dk_files_list(reader.files, DK_FILES_STORE, SCRIPT_FOLDER, 0, 0);
    if (ticket == DK_E_BUSY) { /* other listings are open: the next step asks again */
        reader.state = IDLE;
        return;
    }
    reader.is_requested = 0;
    reader.has_failed = 0;
    if (ticket <= 0) {
        list_failed(ticket);
        return;
    }
    reader.ticket = (uint32_t)ticket;
    reader.count = 0;
    reader.has_more = 0;
    reader.state = LISTING;
}

static void remove_found(uint32_t at)
{
    --reader.count;
    for (uint32_t i = at; i < reader.count; ++i)
        reader.found[i] = reader.found[i + 1u];
}

/* Of two names that clash, the first in order stays. Returns 0 when `file` is left out. */
static int resolve_clash(const found_file *file)
{
    for (uint32_t i = 0; i < reader.count; ++i) {
        if (!script_name_clashes(reader.found[i].name, file->name))
            continue;
        const int is_first = script_name_order(file->name, reader.found[i].name) < 0;
        dk_log(DK_LOG_WARN, "mantra script name used",
               name_hash(is_first ? reader.found[i].name : file->name));
        if (is_first)
            remove_found(i);
        return is_first;
    }
    return 1;
}

/* Keeps the first names in order. */
static void add_found(const found_file *file)
{
    if (!resolve_clash(file))
        return;
    uint32_t at = 0;
    while (at < reader.count && script_name_order(reader.found[at].name, file->name) < 0)
        ++at;
    if (reader.count == SCRIPT_STORE_MAX) {
        reader.has_more = 1;
        if (at == SCRIPT_STORE_MAX)
            return;
        --reader.count;
    }
    for (uint32_t i = reader.count; i > at; --i)
        reader.found[i] = reader.found[i - 1u];
    reader.found[at] = *file;
    ++reader.count;
}

static void take_entry(const dk_file_entry *entry)
{
    if (entry->kind != DK_FILE_FILE)
        return;
    const char *leaf = dk_path_leaf((const char *)entry->path);
    found_file file = {.size = entry->size_bytes};
    const script_file kind = script_name_of_file(leaf, file.name);
    if (kind == SCRIPT_FILE_OTHER)
        return;
    if (kind == SCRIPT_FILE_BAD_NAME)
        dk_log(DK_LOG_WARN, "mantra script bad name", name_hash(leaf));
    else if (script_store_is_shipped(file.name))
        dk_log(DK_LOG_WARN, "mantra script name used", name_hash(file.name));
    else
        add_found(&file);
}

static int is_found(const char *name)
{
    for (uint32_t i = 0; i < reader.count; ++i) {
        if (script_name_order(reader.found[i].name, name) == 0)
            return 1;
    }
    return 0;
}

/* The listing is complete: the scripts with no file go. */
static void finish_listing(void)
{
    for (uint32_t i = script_store_count(); i > 0; --i) {
        const char *name = script_store_at(i - 1u)->name;
        if (!is_found(name))
            script_store_drop(name);
    }
    if (reader.has_more)
        dk_log(DK_LOG_WARN, "mantra over 8 scripts", SCRIPT_STORE_MAX);
    reader.state = READING;
    reader.next = 0;
    if (!reader.count)
        finish_reading();
}

static void list_step(void)
{
    for (uint32_t i = 0; i < ENTRIES_PER_STEP; ++i) {
        const int32_t r =
            dk_files_poll(reader.files, reader.ticket, &reader.entry, sizeof reader.entry);
        if (r == DK_FILES_PENDING)
            return;
        if (r == DK_FILES_ROW) {
            take_entry(&reader.entry);
            continue;
        }
        /* A folder with no file does not exist. */
        if (r == DK_FILES_END || r == DK_E_NOT_FOUND)
            finish_listing();
        else
            list_failed(r);
        return;
    }
}

static void path_of(const char *name, char out[PATH_MAX_BYTES])
{
    char file[FILE_MAX_BYTES];
    dk_text_cat(file, sizeof file, name, SAVED_SCRIPT_SUFFIX);
    (void)dk_path_join(out, PATH_MAX_BYTES, SCRIPT_FOLDER, file);
}

/* A failed read keeps the kept script. A file that is no script drops it.
 * Returns DK_E_BUSY when the store is in use, else 0. */
static int32_t read_file(const found_file *file)
{
    if (!file->size || file->size > SCRIPT_FILE_BYTES_MAX) {
        dk_log(DK_LOG_WARN, "mantra script bad size", file->size);
        script_store_drop(file->name);
        return 0;
    }
    mantra_script *s = mantra_script_alloc(file->size);
    if (!s) {
        dk_log(DK_LOG_WARN, "mantra script no memory", file->size);
        return 0;
    }
    char path[PATH_MAX_BYTES];
    path_of(file->name, path);
    const int32_t n = dk_files_read(reader.files, path, mantra_script_file(s), file->size);
    if (n < 0) {
        mantra_script_free(s);
        dk_log(DK_LOG_WARN, "mantra script not read", (uint32_t)n);
        return n == DK_E_BUSY ? DK_E_BUSY : 0;
    }
    const int32_t r = mantra_script_check(s, file->name, mantra_script_file(s), (uint32_t)n);
    if (r != 0) {
        mantra_script_free(s);
        dk_log(DK_LOG_WARN, "mantra script refused", (uint32_t)r);
        script_store_drop(file->name);
        return 0;
    }
    script_store_keep(s);
    return 0;
}

void script_reader_step(void)
{
    if (reader.is_requested) {
        start_listing();
    } else if (reader.state == LISTING) {
        list_step();
    } else if (reader.state == READING) {
        const int32_t r = read_file(&reader.found[reader.next]);
        /* A read of a busy store sleeps for seconds, so the next files are not tried. */
        if (r == DK_E_BUSY)
            reader.has_failed = 1;
        if (++reader.next == reader.count || r == DK_E_BUSY)
            finish_reading();
    }
}
