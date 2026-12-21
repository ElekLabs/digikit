#!/usr/bin/env bash
# Drop the core object sidecars (`**/build/*.dko.prov.json` under runtime/ and services/) from git: they are build output now
# (docs/plans/generated-objects-in-ci.md), no longer committed. For a branch that still tracks them or changed them: merge main,
# run this, commit. A merge of main that conflicts on a sidecar (modified here, deleted there) is resolved by it: the entry is
# removed from the index, the file stays in the tree as the ignored build output it is.
#
#   tools/devtools/drop-sidecars.sh [--dry-run]
#
# Safe to repeat: with no tracked sidecar it says so and changes nothing. It never touches the working tree files, other paths or
# the objects. The fixtures' sidecars under tests/fixtures stay tracked.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

dry=0
case "${1:-}" in
  "") ;;
  --dry-run) dry=1 ;;
  *) echo "usage: $0 [--dry-run]" >&2; exit 2 ;;
esac

# the merge driver an older worktree-setup.sh wrote to the shared repository config: no sidecar needs it any more
git config --unset-all merge.generated-object.driver || true
git config --unset-all merge.generated-object.name || true

# the index entries, merge conflicts included (an unmerged path is listed once per stage)
mapfile -d '' tracked < <(git ls-files -z -- ':(glob)runtime/**/build/*.dko.prov.json' ':(glob)services/**/build/*.dko.prov.json' | sort -zu)
if ((${#tracked[@]} == 0)); then
  echo "drop-sidecars: no tracked core sidecar; nothing to do"
  exit 0
fi

echo "drop-sidecars: ${#tracked[@]} tracked core sidecar(s)"
if ((dry)); then
  printf '  %s\n' "${tracked[@]}"
  exit 0
fi
git rm --cached -q --ignore-unmatch -- "${tracked[@]}"
echo "drop-sidecars: removed from the index (the files stay as ignored build output); commit the result"
if git rev-parse -q --verify MERGE_HEAD > /dev/null; then
  echo "drop-sidecars: a merge is in progress: resolve any other conflict, then \`git commit\`"
fi
