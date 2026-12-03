/* test/local-count-user-b: test/local-count-user with two keys. Its module id differs, so its keys do: with the first module loaded (three of four units) it is over the limit. */
#define KEYS DK_KEY_A, DK_KEY_B
#include "../../local-count-user/src/module.c"
