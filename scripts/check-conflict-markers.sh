#!/usr/bin/env bash
# Merge guard (README §12): fail if any tracked file still contains Git
# conflict markers left behind by a bad merge.
#
# Only full-line markers count: `<<<<<<< `, `=======` on its own, `>>>>>>> `.
# Markdown setext headings use `===` of any length, so a bare `=======` line
# is only flagged when it sits between a `<<<<<<<` and a `>>>>>>>` line.
set -euo pipefail
cd "$(dirname "$0")/.."

status=0
while IFS= read -r -d '' file; do
  # Skip binary files.
  if ! grep -Iq . "$file" 2>/dev/null; then
    continue
  fi
  if awk '
    /^<<<<<<< / { open = NR }
    /^>>>>>>> / { if (open) { found = 1; print FILENAME ":" open ": conflict block (lines " open "-" NR ")" } open = 0 }
    END { exit found ? 0 : 1 }
  ' "$file"; then
    status=1
  elif grep -nE '^(<<<<<<<|>>>>>>>) ' "$file"; then
    echo "$file: stray conflict marker" >&2
    status=1
  fi
done < <(git ls-files -z)

if [[ $status -ne 0 ]]; then
  echo "Conflict markers found. Resolve the merge before committing." >&2
fi
exit $status
