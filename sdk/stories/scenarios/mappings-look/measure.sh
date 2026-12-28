#!/bin/sh
# PROTOTYPE: the size of each screen's drawing code, compiled for the device (m68k, -Os): code and tables, strings apart.
#     sh sdk/stories/scenarios/mappings-look/measure.sh
cd "$(dirname "$0")/../../../.." || exit 1
gcc=out/tools/m68k-elf/bin/m68k-elf
work=$(mktemp -d)
flags="-mcpu=54418 -std=c11 -Os -ffreestanding -fno-builtin -fno-pic -ffunction-sections -fdata-sections -fno-asynchronous-unwind-tables -fno-unwind-tables -Isdk/include -Iruntime/core/include -Isdk/stories/scenarios"
# one unit per set of entry points: what it keeps is what they cost, shared helpers included
size_of() {
    label=$1
    shift
    {
        echo '#include "mappings-look/screens.h"'
        echo 'void *const entry[] = {'
        for f in "$@"; do echo "(void *)$f,"; done
        echo '};'
    } >"$work/u.c"
    "$gcc-gcc" $flags -c "$work/u.c" -o "$work/u.o" || exit 1
    "$gcc-size" -A "$work/u.o" | awk -v l="$label" '$1 ~ /str/ {s += $2; next} $1 ~ /^\.(text|rodata)/ && $1 !~ /entry/ {n += $2} END {printf "%-14s code %5d  strings %4d\n", l, n, s}'
}
size_of "list" md_list md_learn_hint
size_of "action list" md_list md_no_actions
size_of "mapping page" md_dial_page
size_of "learn header" md_learn
size_of "empty" md_empty
size_of "ALL" md_list md_learn_hint md_no_actions md_dial_page md_learn md_empty
rm -rf "$work"
