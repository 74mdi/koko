#!/usr/bin/env bash
# Is a macOS runner likely to be handed out right now?
#
# This account abandons a queued macOS job after about fifteen to seventeen minutes, and it gets one macOS machine at
# a time. So a job fired while another is queued or running is a job thrown away: it sits in the queue and then dies,
# and the run's colour says nothing about the code. Ask this first.
#
#   scripts/queue-check.sh                       # one line: free or busy, with what is holding it
#   scripts/queue-check.sh --wait 600            # poll until it looks free, up to ten minutes
#   scripts/queue-check.sh --run ios.yml -f only=simulator   # dispatch, but only if the machine is free
#
# Exits 0 when nothing macOS is queued or running in this repository, 1 when something is.
#
# `--run` exists because a check a person can override is a note, not a check. On 2027-01-01 this script printed "busy"
# and the very next line dispatched anyway, three seconds of impatience later, and the job queued behind a machine that
# was winding down. A dispatch that wants to wait for the machine has to go through here, or it is not gated at all.
set -euo pipefail

repo=${REPO:-74mdi/koko}
token=${GITHUB_TOKEN:-${GH_TOKEN:-}}
if [ -z "$token" ]; then echo "queue-check: set GITHUB_TOKEN or GH_TOKEN" >&2; exit 2; fi
api="https://api.github.com/repos/$repo"
auth=(-H "Authorization: Bearer $token")
mac_labels='macos-15|macos-26-intel|macos-latest|macos-13|macos-14'

wait_for=0
dispatch_workflow=""
dispatch_args=()
if [ "${1:-}" = "--wait" ]; then wait_for=${2:-600}; shift 2 || true; fi
if [ "${1:-}" = "--run" ]; then
  dispatch_workflow=${2:?--run needs a workflow file}
  shift 2
  dispatch_args=("$@")
fi

probe() {
  # Every job of every run that is not finished, and whether it asks for a macOS runner.
  python3 - "$repo" "$token" <<'PY'
import json, os, sys, urllib.request, datetime
repo, token = sys.argv[1], sys.argv[2]
def get(url):
    r = urllib.request.Request(url, headers={"Authorization": "Bearer " + token, "Accept": "application/vnd.github+json"})
    return json.load(urllib.request.urlopen(r))
runs = get(f"https://api.github.com/repos/{repo}/actions/runs?per_page=20")["workflow_runs"]
now = datetime.datetime.now(datetime.timezone.utc)
busy = []
for run in runs:
    if run["status"] == "completed":
        continue
    for job in get(run["jobs_url"] + "?per_page=100")["jobs"]:
        if job["status"] == "completed":
            continue
        labels = job.get("labels") or []
        if not any(str(l).startswith("macos") for l in labels):
            continue
        started = job.get("started_at") or run.get("created_at")
        age = ""
        try:
            t = datetime.datetime.fromisoformat(started.replace("Z", "+00:00"))
            age = "%d min" % ((now - t).total_seconds() // 60)
        except Exception:
            pass
        busy.append((run["name"], job["name"], job["status"], job.get("runner_name") or "-", ",".join(labels), age))
if busy:
    print("busy: %d macOS job(s) queued or running in this repository" % len(busy))
    for name, job, status, runner, labels, age in busy:
        print("  %s / %s: %s, runner=%s, labels=%s, age=%s" % (name, job, status, runner, labels, age))
    sys.exit(1)
print("free: no macOS job is queued or running in this repository")
PY
}

# With --run, the probe is a gate: the dispatch happens only when it answers free, and the script's own exit status is
# the dispatch's. Without it, the probe is the answer.
if [ -n "$dispatch_workflow" ]; then
  if [ "$wait_for" -gt 0 ]; then
    deadline=$(( $(date +%s) + wait_for ))
    until probe; do
      if [ "$(date +%s)" -ge "$deadline" ]; then echo "queue-check: still busy after ${wait_for}s, not dispatching"; exit 1; fi
      sleep 45
    done
  else
    probe || { echo "queue-check: busy, not dispatching $dispatch_workflow"; exit 1; }
  fi
  echo "queue-check: free, dispatching $dispatch_workflow ${dispatch_args[*]:-}"
  exec gh workflow run "$dispatch_workflow" "${dispatch_args[@]}"
fi

if [ "$wait_for" -eq 0 ]; then
  probe
  exit $?
fi

deadline=$(( $(date +%s) + wait_for ))
while :; do
  if probe; then exit 0; fi
  if [ "$(date +%s)" -ge "$deadline" ]; then echo "queue-check: still busy after ${wait_for}s"; exit 1; fi
  sleep 45
done
