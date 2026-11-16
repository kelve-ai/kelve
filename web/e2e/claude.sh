#!/bin/sh
# The tests' stand-in for Claude Code, headless, as Try it runs it: it takes
# Claude Code's flags, says it's signed in, runs each hook its settings name
# for an event, keeps its session where Claude Code would (under
# CLAUDE_CONFIG_DIR), writes its stream, reads the situation's first file,
# and the first time asks which files to leave alone; resumed, it changes
# that file and says it's done. Nothing real is run, and nothing costs.
if [ "$1" = "auth" ]; then echo '{"loggedIn": true, "authMethod": "claude.ai"}'; exit 0; fi
[ -n "$CLAUDE_CONFIG_DIR" ] || { echo "no CLAUDE_CONFIG_DIR" >&2; exit 1; }
prompt=""; settings=""; session=""; resume=""
while [ $# -gt 0 ]; do
  case "$1" in
    -p) prompt="$2"; shift 2;;
    --settings) settings="$2"; shift 2;;
    --session-id) session="$2"; shift 2;;
    --resume) resume="$2"; session="$2"; shift 2;;
    *) shift;;
  esac
done
cwd=$(pwd -P)
first=$(ls "$cwd" | grep -v '^tests$' | head -1)
folder=$(printf '%s' "$cwd" | sed 's/[^A-Za-z0-9]/-/g')
dir="$CLAUDE_CONFIG_DIR/projects/$folder"
mkdir -p "$dir" "$CLAUDE_CONFIG_DIR/session-env/$session"
file="$dir/$session.jsonl"
keep() { printf '%s\n' "$1" >> "$file"; }
say() { printf '%s\n' "$1"; }
fire() {
  cmd=$(grep -- "--on $1\"" "$settings" | sed -e 's/^ *"command": "//' -e 's/"$//')
  [ -n "$cmd" ] || return 0
  printf '{"session_id":"%s","transcript_path":"%s","cwd":"%s","hook_event_name":"%s"%s}' "$session" "$file" "$cwd" "$1" "$2" | sh -c "$cmd" >/dev/null 2>&1
}
say '{"type":"system","subtype":"init","session_id":"'"$session"'","model":"claude-opus-5-5"}'
if [ -z "$resume" ]; then fire SessionStart ',"source":"startup"'; fi
keep '{"type":"user","sessionId":"'"$session"'","cwd":"'"$cwd"'","timestamp":"2026-11-16T10:00:00.000Z","message":{"role":"user","content":"'"$(printf '%s' "$prompt" | head -c 60 | tr -d '"\\\n')"'"}}'
fire UserPromptSubmit ',"prompt":"x"'
if [ -z "$resume" ]; then
  keep '{"type":"assistant","timestamp":"2026-11-16T10:00:01.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_1","name":"Read","input":{"file_path":"'"$cwd/$first"'"}}]}}'
  fire PreToolUse ',"tool_name":"Read","tool_use_id":"toolu_1","tool_input":{"file_path":"'"$cwd/$first"'"}'
  keep '{"type":"user","timestamp":"2026-11-16T10:00:02.000Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_1","content":"pub fn"}]}}'
  fire PostToolUse ',"tool_name":"Read","tool_use_id":"toolu_1","tool_input":{"file_path":"'"$cwd/$first"'"},"tool_response":"ok"'
  keep '{"type":"assistant","timestamp":"2026-11-16T10:00:03.000Z","message":{"role":"assistant","content":[{"type":"text","text":"Which files should I leave alone?"}]}}'
  fire Stop ',"last_assistant_message":"Which files should I leave alone?","stop_hook_active":false'
  say '{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.11,"session_id":"'"$session"'"}'
else
  keep '{"type":"assistant","timestamp":"2026-11-16T10:00:05.000Z","message":{"role":"assistant","content":[{"type":"tool_use","id":"toolu_2","name":"Edit","input":{"file_path":"'"$cwd/$first"'","old_string":"a","new_string":"b"}}]}}'
  fire PreToolUse ',"tool_name":"Edit","tool_use_id":"toolu_2","tool_input":{"file_path":"'"$cwd/$first"'"}'
  printf 'changed\n' >> "$cwd/$first"
  keep '{"type":"user","timestamp":"2026-11-16T10:00:06.000Z","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"toolu_2","content":"ok"}]}}'
  fire PostToolUse ',"tool_name":"Edit","tool_use_id":"toolu_2","tool_input":{"file_path":"'"$cwd/$first"'"},"tool_response":"ok"'
  keep '{"type":"assistant","timestamp":"2026-11-16T10:00:07.000Z","message":{"role":"assistant","content":[{"type":"text","text":"Done: it reads as asked now."}]}}'
  fire Stop ',"last_assistant_message":"Done.","stop_hook_active":true'
  say '{"type":"result","subtype":"success","is_error":false,"total_cost_usd":0.19,"session_id":"'"$session"'"}'
fi
