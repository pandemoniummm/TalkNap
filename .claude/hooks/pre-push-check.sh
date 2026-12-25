#!/bin/sh
# PreToolUse: before a git push, runs clippy and the tests, and stops the push when one fails. Skipped when only
# files that CI skips too (paths-ignore in .github/workflows/build.yml) differ from main.
. "$(dirname "$0")/command.sh"
parts="$(printf '%s\n' "$cmd" | tr ';|&' '\n\n\n')"
printf '%s\n' "$parts" | grep -E '^[[:space:]({]*([A-Za-z_]+=[^[:space:]]*[[:space:]]+)*git([[:space:]]+-[^[:space:]]+([[:space:]]+[^-[:space:]][^[:space:]]*)?)*[[:space:]]+push([[:space:]]|$)' |
  grep -Evq -- '[[:space:]](--delete|-d|--dry-run|-n)([[:space:]]|$)' || exit 0

root="$(git rev-parse --show-toplevel 2>/dev/null)" || root="$CLAUDE_PROJECT_DIR"
cd "$root" 2>/dev/null && grep -q '^name = "talknap"' Cargo.toml 2>/dev/null || exit 0

# Everything that differs from main, uncommitted and new files included: the same command may commit them first.
if base="$(git merge-base origin/main HEAD 2>/dev/null)"; then
  { git diff --name-only "$base"; git ls-files --others --exclude-standard; } |
    grep -Evq '^("?site/|"?docs/|\.github/workflows/pages\.yml$)|\.md"?$' || exit 0
fi

command -v cargo >/dev/null 2>&1 || PATH="$HOME/.cargo/bin:$PATH"
check() {
  out="$("$@" 2>&1 </dev/null)" && return
  { echo "푸시를 멈췄습니다: $* 실패"; printf '%s\n' "$out" | tail -n 60; } >&2
  exit 2
}
check cargo clippy --locked --all-targets -- -D warnings
check cargo test --locked
exit 0
