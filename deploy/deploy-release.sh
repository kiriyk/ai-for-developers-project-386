#!/usr/bin/env bash
set -euo pipefail

command_pattern='^deploy (v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)) (sha256:[0-9a-f]{64})$'
if [[ ! ${SSH_ORIGINAL_COMMAND:-} =~ $command_pattern ]]; then
  echo "Expected: deploy vMAJOR.MINOR.PATCH sha256:DIGEST" >&2
  exit 64
fi

tag=${BASH_REMATCH[1]}
export OKOSHKO_RELEASE_IMAGE="ghcr.io/kiriyk/okoshko@${BASH_REMATCH[5]}"

release_dir=$(cd -- "$(dirname -- "$0")" && pwd)
cd "$HOME/okoshko"
exec 9>"$release_dir/deploy.lock"
flock -w 120 9

compose=(docker compose --project-name okoshko -f compose.yaml -f "$release_dir/compose.release.yaml")
"${compose[@]}" pull app
"${compose[@]}" up -d --no-build app
container=$("${compose[@]}" ps -q app)
running_image=$(docker inspect --format '{{.Config.Image}}' "$container")
if [[ $running_image != "$OKOSHKO_RELEASE_IMAGE" ]]; then
  echo "App container has an unexpected image: $running_image" >&2
  exit 1
fi

curl --silent --show-error --fail --max-time 10 --retry 5 --retry-connrefused \
  http://127.0.0.1:8092/api/health | jq -e '.status == "ok"' >/dev/null
printf 'Deployed %s as %s\n' "$tag" "$OKOSHKO_RELEASE_IMAGE"
