// File read log of native processes through DYLD_INSERT_LIBRARIES (the Vitest read audit does not see cargo tests or their children).
// Writes "KIND program path": R opened to read, D directory listed, S stat of an existing file, X spawned program,
// to $DIGI_OPEN_LOG, for paths under $DIGI_OPEN_ROOT (X: all). Usage: docs/TESTING.md "Cached integration targets".
#include <dirent.h>
#include <fcntl.h>
#include <spawn.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/param.h>
#include <sys/stat.h>
#include <unistd.h>

static void note(char kind, const char *path)
{
    const char *log = getenv("DIGI_OPEN_LOG"), *root = getenv("DIGI_OPEN_ROOT");
    if (!log || !root || !path)
        return;
    char full[MAXPATHLEN * 2], line[MAXPATHLEN * 2 + 4];
    if (path[0] != '/') {
        char cwd[MAXPATHLEN];
        if (!getcwd(cwd, sizeof cwd))
            return;
        snprintf(full, sizeof full, "%s/%s", cwd, path);
    } else
        snprintf(full, sizeof full, "%s", path);
    if (kind != 'X' && strncmp(full, root, strlen(root)))
        return;
    int n = snprintf(line, sizeof line, "%c %s %s\n", kind, getprogname(), full);
    int fd = open(log, O_WRONLY | O_APPEND | O_CREAT, 0644);
    if (fd >= 0) {
        (void)!write(fd, line, n);
        close(fd);
    }
}
static int my_open(const char *p, int f, ...)
{
    va_list a;
    va_start(a, f);
    int m = va_arg(a, int);
    va_end(a);
    int r = open(p, f, m);
    if (r >= 0 && (f & O_ACCMODE) == O_RDONLY)
        note('R', p);
    return r;
}
static int my_openat(int d, const char *p, int f, ...)
{
    va_list a;
    va_start(a, f);
    int m = va_arg(a, int);
    va_end(a);
    int r = openat(d, p, f, m);
    if (r >= 0 && (f & O_ACCMODE) == O_RDONLY) {
        if (p[0] == '/' || d == AT_FDCWD)
            note('R', p);
        else {
            char base[MAXPATHLEN], full[MAXPATHLEN * 2];
            if (fcntl(d, F_GETPATH, base) == 0) {
                snprintf(full, sizeof full, "%s/%s", base, p);
                note('R', full);
            }
        }
    }
    return r;
}
static FILE *my_fopen(const char *p, const char *m)
{
    FILE *r = fopen(p, m);
    if (r && m[0] == 'r')
        note('R', p);
    return r;
}
static DIR *my_opendir(const char *p)
{
    DIR *r = opendir(p);
    if (r)
        note('D', p);
    return r;
}
static int my_scandir(const char *p, struct dirent ***n, int (*s)(const struct dirent *),
                      int (*c)(const struct dirent **, const struct dirent **))
{
    int r = scandir(p, n, s, c);
    if (r >= 0)
        note('D', p);
    return r;
}
static int my_stat(const char *p, struct stat *s)
{
    int r = stat(p, s);
    if (!r)
        note('S', p);
    return r;
}
static int my_lstat(const char *p, struct stat *s)
{
    int r = lstat(p, s);
    if (!r)
        note('S', p);
    return r;
}
static int my_posix_spawn(pid_t *pid, const char *p, const posix_spawn_file_actions_t *fa,
                          const posix_spawnattr_t *at, char *const av[], char *const ev[])
{
    note('X', p);
    return posix_spawn(pid, p, fa, at, av, ev);
}
static int my_posix_spawnp(pid_t *pid, const char *p, const posix_spawn_file_actions_t *fa,
                           const posix_spawnattr_t *at, char *const av[], char *const ev[])
{
    note('X', p[0] == '/' ? p : p);
    return posix_spawnp(pid, p, fa, at, av, ev);
}
static int my_execve(const char *p, char *const av[], char *const ev[])
{
    note('X', p);
    return execve(p, av, ev);
}
#define I(n)                                                                                       \
    __attribute__((used)) static struct {                                                          \
        const void *r, *o;                                                                         \
    } i_##n                                                                                        \
        __attribute__((section("__DATA,__interpose"))) = {(const void *)my_##n, (const void *)n};
I(open)
I(openat) I(fopen) I(opendir) I(scandir) I(stat) I(lstat) I(posix_spawn) I(posix_spawnp) I(execve)
