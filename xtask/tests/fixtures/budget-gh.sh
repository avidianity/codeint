#!/bin/bash
set -euo pipefail

issue_snapshot() {
  if [[ "$1" == api ]]; then
    [[ "$3" == --slurp && "$4" == 'repos/{owner}/{repo}/issues?labels=budget&state=open&per_page=100' ]] || return 1
    if [[ -f issue ]]; then
      printf '%s\n' '[[{"title":"Feedback budget: CI gate","number":681,"pull_request":{}},{"title":"Feedback budget: CI gate","number":682,"body":"<!-- codeint-feedback-budget:hook -->"}],[{"title":"CI gate is approaching its budget","number":683,"body":"<!-- codeint-feedback-budget:ci-gate -->"}]]'
    else
      printf '%s\n' '[[]]'
    fi
  else
    if [[ -f issue ]]; then
      printf '%s\n' '[{"title":"Feedback budget: CI gate","number":683}]'
    else
      printf '%s\n' '[]'
    fi
  fi
}

wait_for_readers() {
  if [[ "$SERIALIZED" == no ]]; then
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
    if [[ "$SERIALIZED" == yes ]]; then
      [[ "$3" == --title && "$4" == 'Feedback budget: CI gate' ]]
      [[ "$8" == *'<!-- codeint-feedback-budget:ci-gate -->' ]]
    fi
    printf 'create\n' >> actions
    touch issue
    ;;
  "issue comment")
    printf 'comment %s\n' "$3" >> actions
    ;;
  *)
    exit 1
    ;;
esac
