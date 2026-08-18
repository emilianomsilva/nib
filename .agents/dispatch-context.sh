#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $0 <task-id>" >&2
  exit 2
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
repo_root="$(cd "$script_dir/.." && pwd -P)"
task_id="$1"
task_file=""

for candidate in "$repo_root"/.agents/tasks/*.json; do
  if jq -e --arg expected "$task_id" '.id == $expected' "$candidate" >/dev/null; then
    task_file="$(realpath -m -- "$candidate")"
    break
  fi
done

if [[ -z "$task_file" ]]; then
  echo "unknown task id: $task_id" >&2
  exit 1
fi

task_status="$(jq -r '.status' "$task_file")"
case "$task_status" in
  ready|running|debug) ;;
  *)
    echo "task is not dispatchable: $task_id=$task_status" >&2
    exit 1
    ;;
esac

absolute_path() {
  local relative_path="$1"
  case "$relative_path" in
    /*) realpath -m -- "$relative_path" ;;
    *) realpath -m -- "$repo_root/$relative_path" ;;
  esac
}

path_array() {
  local field="$1"
  while IFS= read -r relative_path; do
    [[ -z "$relative_path" ]] && continue
    absolute_path "$relative_path"
  done < <(jq -r ".$field[]?" "$task_file") | jq -R -s 'split("\n") | map(select(length > 0))'
}

task_docs="$(path_array docs)"
output_files="$(path_array output_files)"

while IFS= read -r path; do
  [[ "$path" == /* ]] || { echo "non-absolute task doc path: $path" >&2; exit 1; }
  [[ -e "$path" ]] || { echo "missing task doc path: $path" >&2; exit 1; }
done < <(jq -r '.[]' <<<"$task_docs")

while IFS= read -r path; do
  [[ "$path" == /* ]] || { echo "non-absolute output path: $path" >&2; exit 1; }
done < <(jq -r '.[]' <<<"$output_files")

jq -n \
  --arg task_id "$task_id" \
  --arg repo_root "$repo_root" \
  --arg workdir "$repo_root" \
  --arg manifest "$(realpath -m -- "$repo_root/.agents/manifest.md")" \
  --arg config "$(realpath -m -- "$repo_root/.agents/config.json")" \
  --arg state_file "$(realpath -m -- "$repo_root/.agents/state/progress.json")" \
  --arg task_file "$task_file" \
  --arg status "$task_status" \
  --argjson task_docs "$task_docs" \
  --argjson output_files "$output_files" \
  '{
    task_id: $task_id,
    status: $status,
    repo_root: $repo_root,
    workdir: $workdir,
    manifest: $manifest,
    config: $config,
    state_file: $state_file,
    task_file: $task_file,
    task_docs: $task_docs,
    output_files: $output_files
  }'
