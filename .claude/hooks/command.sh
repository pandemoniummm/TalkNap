# Sourced by the hooks here. Sets $cmd to the shell command in the hook's JSON input (stdin), with every
# backslash turned into "/". No jq or python: Git Bash on Windows has neither.
cmd="$(tr -d '\r\n' |
  sed -nE 's/.*"tool_input" *: *\{(.*[,{ ])?"command" *: *"(([^"\\]|\\.)*)".*/\2/p; s/.*"tool_input" *: *\{ *"command" *: *"(([^"\\]|\\.)*)".*/\1/p' |
  head -n 1 | sed -e 's/\\\\/\//g' -e 's/\\"/"/g' -e 's/\\[rt]/ /g' | awk '{ gsub(/\\n/, "\n"); print }')"
