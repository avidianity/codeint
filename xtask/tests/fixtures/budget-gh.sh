#!/bin/bash
set -eu

case "$1 $2" in
  "api --paginate"|"issue list")
    if [[ "$1" == api ]]; then
      [[ "$3" == --slurp && "$4" == 'repos/{owner}/{repo}/issues?labels=budget&state=open&per_page=100' ]]
      snapshot='[[]]'
      if [[ -f issue ]]; then
        snapshot='[[{"title":"Feedback budget: CI gate","number":681,"pull_request":{}},{"title":"Feedback budget: CI gate","number":682,"body":"<!-- codeint-feedback-budget:hook -->"}],[{"title":"CI gate is approaching its budget","number":683,"body":"<!-- codeint-feedback-budget:ci-gate -->"}]]'
      fi
    else
      snapshot='[]'
      if [[ -f issue ]]; then
        snapshot='[{"title":"Feedback budget: CI gate","number":683}]'
      fi
    fi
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
