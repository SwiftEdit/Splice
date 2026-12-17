#!/usr/bin/env bash
# Lists crates that splice_deps_egui and splice_deps_gpui would both link
# (on any platform Splice ships for). Every crate listed must be added to
# crates/splice-deps (Cargo.toml + lib.rs), else the dynamic build fails
# with "cannot satisfy dependencies so `<crate>` only shows up once".
# Also checks that splice-deps adds no crate the normal build does not have
# (a crate listed there that the build otherwise lacks is compiled with
# default features off and can fail, e.g. no_std on macOS).
# Run after updating egui or GPUI. Exit code 1 when something is wrong.
set -euo pipefail
cd "$(dirname "$0")/.."
status=0
for t in x86_64-unknown-linux-gnu x86_64-pc-windows-msvc aarch64-apple-darwin x86_64-apple-darwin; do
  out=$(cargo tree -q -e normal --target "$t" -p splice --features splice/dynamic --no-dedupe --prefix depth -f '{p}' | awk '
    # Collect each subtree of splice-deps, splice-deps-egui and splice-deps-gpui
    # (proc-macro crates and their subtrees are skipped: they are never linked).
    {
      match($0, /^[0-9]+/); d = substr($0, 1, RLENGTH) + 0; rest = substr($0, RLENGTH + 1)
      sub(/ \(\*\)$/, "", rest); split(rest, w, " "); key = w[1] " " w[2]
      if (skip >= 0 && d > skip) next; skip = -1
      if (root != "" && d <= rootd) root = ""
      if (rest ~ /\(proc-macro\)/) { skip = d; next }
      if (root != "") in_[root, key] = 1
      if (root == "" && (w[1] == "splice-deps" || w[1] == "splice-deps-egui" || w[1] == "splice-deps-gpui") && !(w[1] in seen)) {
        root = w[1]; rootd = d; seen[w[1]] = 1
      }
    }
    BEGIN { skip = -1 }
    END {
      for (k in in_) {
        split(k, p, SUBSEP)
        if (p[1] == "splice-deps-egui" && in_["splice-deps-gpui", p[2]] && !in_["splice-deps", p[2]] && p[2] !~ /^splice-deps /) print p[2]
      }
    }' | sort)
  base=$(cargo tree -q -e normal --target "$t" -p splice --prefix none -f '{p}' | sed 's/ (.*//' | sort -u)
  dyn=$(cargo tree -q -e normal --target "$t" -p splice --features splice/dynamic --prefix none -f '{p}' | sed 's/ (.*//' | grep -v '^splice-deps' | sort -u)
  extra=$(comm -13 <(echo "$base") <(echo "$dyn"))
  if [[ -n "$extra" ]]; then
    echo "$t: in splice-deps but not in the normal build (remove):"; echo "$extra" | sed 's/^/  /'; status=1
  fi
  if [[ -n "$out" ]]; then
    echo "$t: linked by both splice_deps_egui and splice_deps_gpui:"; echo "$out" | sed 's/^/  /'; status=1
  fi
done
[[ $status == 0 ]] && echo "OK: egui and GPUI libraries share no crate outside splice_deps"
exit $status
