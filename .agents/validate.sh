#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
agent_root="$repo_root/.agents"
task_dir="$agent_root/tasks"
state_file="$agent_root/state/progress.json"
review_file="$agent_root/reviews/completed-tasks.md"

command -v jq >/dev/null
command -v rg >/dev/null
bash -n "$agent_root/dispatch-context.sh"

jq empty "$agent_root/config.json"
jq empty "$state_file"

mapfile -t task_files < <(rg --files "$task_dir" -g '*.json' | sort -V)
test "${#task_files[@]}" -gt 0

task_ids=()
task_statuses=()
for task_file in "${task_files[@]}"; do
  jq empty "$task_file"
  task_id="$(jq -r '.id' "$task_file")"
  task_status="$(jq -r '.status' "$task_file")"
  test "$task_id" != "null"
  case "$task_status" in
    pending|ready|running|review|debug|done|failed) ;;
    *) echo "invalid task status: $task_id=$task_status" >&2; exit 1 ;;
  esac
  task_ids+=("$task_id")
  task_statuses+=("$task_id=$task_status")
  if [[ "$task_status" == done ]]; then
    rg -Fq "$task_id" "$review_file"
  fi
done

duplicate_ids="$(printf '%s\n' "${task_ids[@]}" | sort | uniq -d)"
test -z "$duplicate_ids"

all_task_ids="$(printf '%s\n' "${task_ids[@]}" | sort)"
for task_file in "${task_files[@]}"; do
  while IFS= read -r dependency; do
    test -z "$dependency" && continue
    printf '%s\n' "$all_task_ids" | rg -Fxq "$dependency"
  done < <(jq -r '.dependencies[]?' "$task_file")
done

mapfile -t state_ids < <(jq -r '.tasks | keys[]' "$state_file" | sort)
test "$(printf '%s\n' "${state_ids[@]}")" = "$all_task_ids"

for task_status in "${task_statuses[@]}"; do
  task_id="${task_status%%=*}"
  expected_status="${task_status#*=}"
  actual_status="$(jq -r --arg id "$task_id" '.tasks[$id].status' "$state_file")"
  test "$actual_status" = "$expected_status"
done

mapfile -t expected_completed < <(printf '%s\n' "${task_statuses[@]}" | awk -F= '$2 == "done" {print $1}' | sort)
mapfile -t actual_completed < <(jq -r '.completed[]' "$state_file" | sort)
test "$(printf '%s\n' "${actual_completed[@]}")" = "$(printf '%s\n' "${expected_completed[@]}")"

mapfile -t expected_failed < <(printf '%s\n' "${task_statuses[@]}" | awk -F= '$2 == "failed" {print $1}' | sort)
mapfile -t actual_failed < <(jq -r '.failed[]' "$state_file" | sort)
test "$(printf '%s\n' "${actual_failed[@]}")" = "$(printf '%s\n' "${expected_failed[@]}")"

while IFS= read -r batch_task; do
  test -z "$batch_task" && continue
  printf '%s\n' "${task_ids[@]}" | rg -Fxq "$batch_task"
  batch_status="$(jq -r --arg id "$batch_task" '.tasks[$id].status' "$state_file")"
  case "$batch_status" in
    ready|running|review|debug) ;;
    *) echo "current batch contains non-runnable task: $batch_task=$batch_status" >&2; exit 1 ;;
  esac
done < <(jq -r '.current_batch[]' "$state_file")

current_task="$(jq -r '.current_batch[0] // empty' "$state_file")"
if [[ -n "$current_task" ]]; then
  dispatch_context="$(bash "$agent_root/dispatch-context.sh" "$current_task")"
  jq -e '
    (.repo_root | startswith("/")) and
    (.workdir | startswith("/")) and
    (.manifest | startswith("/")) and
    (.config | startswith("/")) and
    (.state_file | startswith("/")) and
    (.task_file | startswith("/")) and
    (all(.task_docs[]; startswith("/"))) and
    (all(.output_files[]; startswith("/")))
  ' <<<"$dispatch_context" >/dev/null
fi

echo "agent metadata valid: ${#task_ids[@]} tasks"
