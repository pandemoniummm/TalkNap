#!/bin/sh
# PreToolUse: on Windows, stops Claude from starting TalkNap.exe from its own shell (CLAUDE.md, "Windows에서
# Claude가 지킬 것"). Only running it is blocked: naming it (Defender scan, hash, copy, explorer.exe) is fine.
case "${TALKNAP_HOOK_OS:-$(uname -s)}" in MINGW* | MSYS* | CYGWIN*) ;; *) exit 0 ;; esac
. "$(dirname "$0")/command.sh"

exe='["'\'']?([^"'\'';|&]*/)?talknap(\.exe)?["'\'']?([[:space:]]|$)'
lead='^[[:space:]({]*([a-z_]+=[^[:space:]]*[[:space:]]+)*'
# one simple command per line ("{ " opens a PowerShell or shell block)
parts="$(printf '%s\n' "$cmd" | tr ';|&' '\n\n\n' | awk '{ gsub(/[{][[:space:]]/, "\n"); print }')"

block() {
  echo "TalkNap.exe를 Claude의 셸에서 바로 실행하지 않습니다(가짜 설치가 생기거나 진짜 루트 인증서가 등록될 수 있음). Start-Process explorer.exe \"<exe 경로>\"로 띄우세요. CLAUDE.md의 \"Windows에서 Claude가 지킬 것\"을 보세요." >&2
  exit 2
}

# a path, on its own or after & (split off above)
printf '%s\n' "$parts" | grep -Eiq "$lead(\"[^\"]*/talknap(\.exe)?\"|'[^']*/talknap(\.exe)?'|[^[:space:]\"']*talknap(\.exe)?)([[:space:])}]|\$)" && block
# Start-Process / start / saps with TalkNap itself as the program
printf '%s\n' "$parts" | grep -Ei "$lead(start-process|start|saps|cmd(\.exe)?[[:space:]]+/+c([[:space:]]+start)?)[[:space:]]" |
  grep -Eiv '[[:space:]"'\'']([^[:space:]"'\'']*/)?explorer(\.exe)?["'\'']?([[:space:]]|$)' | grep -Eiq "$exe" && block
# cargo run starts the app too, unless it is one of the tools
printf '%s\n' "$parts" | grep -Ei "${lead}cargo([[:space:]]+\+[^[:space:]]+)?[[:space:]]+(run|r)([[:space:]]|\$)" |
  grep -Eivq -- '--(manifest-path|example)' && block
exit 0
