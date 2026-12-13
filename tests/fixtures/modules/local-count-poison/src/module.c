/* test/local-count-poison: test/local-count-user with the one key that makes the test service local-count panic (`POISON_KEY` of tests/fixtures/services/local-count). */
#define KEYS 0xdeadbeefu
#include "../../local-count-user/src/module.c"
