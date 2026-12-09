#!/bin/bash
set -euo pipefail

parse_api_endpoint() {
  local endpoint=""
  local has_slurp="no"
  local has_no_cache="no"
  local prev=""
  local arg
  for arg in "$@"; do
    case "$arg" in
      --slurp) has_slurp="yes" ;;
      repos/*) endpoint="$arg" ;;
    esac
    if [[ "$prev" == -H && "$arg" == "Cache-Control: no-cache" ]]; then
      has_no_cache="yes"
    fi
    prev="$arg"
  done
  [[ "$has_slurp" == yes && "$has_no_cache" == yes ]] || return 1
  printf '%s\n' "$endpoint"
}

labelled_issues_snapshot() {
  if [[ -f labelled-issues.json ]]; then
    cat labelled-issues.json
    return
  fi
  if [[ -f issue && "${LABEL_FILTER_LAG:-no}" != yes ]]; then
    printf '%s\n' '[[{"title":"Feedback budget: CI gate","number":681,"pull_request":{}},{"title":"Feedback budget: CI gate","number":682,"labels":[{"name":"budget"}],"body":"<!-- codeint-feedback-budget:hook -->"}],[{"title":"CI gate is approaching its budget","number":683,"pull_request":null,"labels":[{"name":"budget"}],"body":"<!-- codeint-feedback-budget:ci-gate -->"}]]'
    return
  fi
  printf '%s\n' '[[]]'
}

open_issues_snapshot() {
  if [[ -f open-issues.json ]]; then
    cat open-issues.json
    return
  fi
  if [[ -f issue ]]; then
    printf '%s\n' '[[{"title":"Feedback budget: CI gate","number":681,"pull_request":{}},{"title":"CI gate is approaching its budget","number":683,"pull_request":null,"labels":[{"name":"budget"}],"body":"<!-- codeint-feedback-budget:ci-gate -->"}]]'
    return
  fi
  printf '%s\n' '[[]]'
}

issue_snapshot() {
  if [[ "$1" != api ]]; then
    if [[ -f issue ]]; then
      printf '%s\n' '[{"title":"Feedback budget: CI gate","number":683}]'
      return
    fi
    printf '%s\n' '[]'
    return
  fi
  local endpoint
  endpoint=$(parse_api_endpoint "$@") || return 1
  case "$endpoint" in
    'repos/{owner}/{repo}/issues?labels=budget&state=open&per_page=100')
      labelled_issues_snapshot
      ;;
    'repos/{owner}/{repo}/issues?state=open&per_page=100')
      open_issues_snapshot
      ;;
    *)
      return 1
      ;;
  esac
}

wait_for_readers() {
  if [[ "${SERIALIZED:-yes}" == no ]]; then
    touch "$FILER-listed"
    for attempt in {1..100}; do
      if [[ -f first-listed && -f second-listed ]]; then
        break
      fi
      sleep 0.02
    done
    [[ -f first-listed && -f second-listed ]]
  fi
}

case "$1 $2" in
  "api --paginate"|"issue list")
    snapshot=$(issue_snapshot "$@")
    wait_for_readers
    printf '%s\n' "$snapshot"
    ;;
  "issue create")
    if [[ "${SERIALIZED:-yes}" == yes ]]; then
      [[ "$3" == --title && "$4" == 'Feedback budget: CI gate' ]]
      [[ "$5" == --label && "$6" == budget ]]
      [[ "$8" == *'<!-- codeint-feedback-budget:ci-gate -->' ]]
    fi
    printf 'create\n' >> actions
    touch issue
    ;;
  "issue edit")
    [[ $# -eq 5 && "$4" == --add-label && "$5" == budget ]]
    printf 'edit %s --add-label %s\n' "$3" "$5" >> actions
    ;;
  "issue comment")
    printf 'comment %s\n' "$3" >> actions
    ;;
  *)
    exit 1
    ;;
esac
