#!/bin/sh
# PROTOTYPE: the size of the drawing code, compiled for the device (m68k, -Os): code and tables, strings apart.
#     sh sdk/stories/scenarios/mappings-look/measure.sh
cd "$(dirname "$0")/../../../.." || exit 1
gcc=out/tools/m68k-elf/bin/m68k-elf
work=$(mktemp -d)
flags="-mcpu=54418 -std=c11 -Os -ffreestanding -fno-builtin -fno-pic -ffunction-sections -fdata-sections -fno-asynchronous-unwind-tables -fno-unwind-tables -Isdk/include -Iruntime/core/include -Isdk/stories/scenarios/mappings-look"
# one unit per set of entry points: what it keeps is what they cost, shared helpers included
bytes_of() {
    {
        for h in open_list mapping_screens shortcut_screens; do echo "#include \"$h.h\""; done
        echo 'void *const entry[] = {'
        for f in "$@"; do echo "(void *)$f,"; done
        echo '};'
    } >"$work/u.c"
    "$gcc-gcc" $flags -c "$work/u.c" -o "$work/u.o" || exit 1
    "$gcc-size" -A "$work/u.o" | awk '$1 ~ /str/ {s += $2; next} $1 ~ /^\.(text|rodata)/ && $1 !~ /entry/ {n += $2} END {print n + 0}'
}
common="open_list_draw open_list_filter_draw open_list_hint step_header_draw key_caps_draw empty_text"
base=$(bytes_of $common)
midi=$(bytes_of $common md_dial_page md_empty)
keys=$(bytes_of $common keys_page_draw)
all=$(bytes_of $common md_dial_page md_empty keys_page_draw)
printf 'common entries        %5d\n' "$base"
printf 'MIDI mappings, own    %5d\n' $((midi - base))
printf 'shortcut manager, own %5d\n' $((keys - base))
printf 'all                   %5d\n' "$all"
rm -rf "$work"
