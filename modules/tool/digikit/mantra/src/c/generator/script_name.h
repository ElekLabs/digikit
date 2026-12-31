/* script_name: the names of saved scripts, their file names and their order. */
#ifndef SCRIPT_NAME_H
#define SCRIPT_NAME_H

#define SAVED_SCRIPT_SUFFIX ".script"
/* The longest name, in bytes. */
#define SAVED_SCRIPT_NAME_MAX 20u

typedef enum script_file {
    SCRIPT_FILE_OTHER,    /* no script suffix */
    SCRIPT_FILE_BAD_NAME, /* not 1 to 20 letters, digits, spaces, "-" or "_" */
    SCRIPT_FILE_NAMED
} script_file;

/* `name` is valid only for SCRIPT_FILE_NAMED. */
script_file script_name_of_file(const char *file, char name[SAVED_SCRIPT_NAME_MAX + 1u]);

/* The order of the list: by bytes. 0 for the same name. */
int script_name_order(const char *a, const char *b);

/* 1 when the names differ in letter case only, or not at all. */
int script_name_clashes(const char *a, const char *b);

#endif
