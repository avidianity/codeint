#!/bin/bash
set -euo pipefail

issue_snapshot() {
  if [[ "$1" == api ]]; then
    local endpoint=""
    local has_slurp="no"
    local has_no_cache="no"
    local prev=""
    local arg
    for arg in "$@"; do
      if [[ "$arg" == --slurp ]]; then
        has_slurp="yes"
      elif [[ "$prev" == -H && "$arg" == "Cache-Control: no-cache" ]]; then
        has_no_cache="yes"
      elif [[ "$arg" == repos/* ]]; then
        endpoint="$arg"
      fi
      prev="$arg"
    done
    [[ "$has_slurp" == yes && "$has_no_cache" == yes ]] || return 1
    case "$endpoint" in
      'repos/{owner}/{repo}/issues?labels=budget&state=open&per_page=100')
        if [[ -f labelled-issues.json ]]; then
          cat labelled-issues.json
        elif [[ -f issue && "${LABEL_FILTER_LAG:-no}" != yes ]]; then
          printf '%s\n' '[[{"title":"Feedback budget: CI gate","number":681,"pull_request":{}},{"title":"Feedback budget: CI gate","number":682,"labels":[{"name":"budget"}],"body":"<!-- codeint-feedback-budget:hook -->"}],[{"title":"CI gate is approaching its budget","number":683,"pull_request":null,"labels":[{"name":"budget"}],"body":"<!-- codeint-feedback-budget:ci-gate -->"}]]'
        else
          printf '%s\n' '[[]]'
        fi
        ;;
      'repos/{owner}/{repo}/issues?state=open&per_page=100')
        if [[ -f open-issues.json ]]; then
          cat open-issues.json
        elif [[ -f issue ]]; then
          printf '%s\n' '[[{"title":"Feedback budget: CI gate","number":681,"pull_request":{}},{"title":"CI gate is approaching its budget","number":683,"pull_request":null,"labels":[{"name":"budget"}],"body":"<!-- codeint-feedback-budget:ci-gate -->"}]]'
        else
          printf '%s\n' '[[]]'
        fi
        ;;
      *)
        return 1
        ;;
    esac
  else
    if [[ -f issue ]]; then
      printf '%s\n' '[{"title":"Feedback budget: CI gate","number":683}]'
    else
      printf '%s\n' '[]'
    fi
  fi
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
