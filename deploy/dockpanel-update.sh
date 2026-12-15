#!/usr/bin/env bash
set -euo pipefail
umask 077
: "${REGISTRY_PREFIX:?registry/namespace}" "${BLOG_URL:?https://blog.example.com}"
[[ $REGISTRY_PREFIX =~ ^[a-z0-9.-]+/[a-z0-9_-]+$ && $BLOG_URL =~ ^https://[a-zA-Z0-9.-]+$ ]]
repo=iDevOrz/inkwell
branch=release/git-deploy
state=/var/lib/inkwell-deploy
mkdir -p "$state"
exec 9>/run/inkwell-deploy.lock
flock -n 9 || exit 0
cd "$state"
if [[ -e pending ]]; then echo "Inspect pending deployment before retrying" >&2; exit 1; fi
api=https://api.github.com/repos/$repo
head_sha() {
  curl -fsS --retry 1 --max-time 20 "$api/git/ref/heads/$branch" |
    python3 -c 'import json,sys; print(json.load(sys.stdin)["object"]["sha"])'
}
release=$(head_sha)
[[ $release =~ ^[a-f0-9]{40}$ ]]
if [[ -f current && $(cat current) == "$release" ]]; then exit 0; fi
curl -fsS --retry 1 --max-time 20 -H 'Accept: application/vnd.github.raw+json' \
  "$api/contents/deploy/images.lock?ref=$release" -o manifest
read -r sha backend frontend other <manifest
[[ -z $other && $sha =~ ^[a-f0-9]{40}$ && $backend =~ ^sha256:[a-f0-9]{64}$ && $frontend =~ ^sha256:[a-f0-9]{64}$ ]]
guard() {
  awk '/MemAvailable:/ {ok=($2>=393216)} END {exit !ok}' /proc/meminfo &&
  awk '{exit !($1 < 2)}' /proc/loadavg &&
  df -Pk /var/lib/docker | awk 'END {exit !($4>=6291456)}' &&
  awk '/^full / {split($2,v,"="); exit !(v[2]<10)}' /proc/pressure/io ||
  { echo 'Resource pressure, deferring deployment' >&2; exit 1; }
}
inspect() { docker inspect -f "$2" "dockpanel-git-inkwell-$1"; }
check() {
  local name="dockpanel-git-inkwell-$1"
  [[ $(inspect "$1" '{{.State.Running}}') == true ]] || return 1
  docker exec "$name" printenv | grep -Fxq "$2=true" || return 1
}
health() {
  check backend TRUST_PROXY_HEADERS &&
  check frontend INKWELL_TRUST_PROXY_HEADERS &&
  check frontend INKWELL_TRUST_REAL_IP_HEADER &&
  docker exec dockpanel-git-inkwell-backend inkwell healthcheck &&
  docker exec dockpanel-git-inkwell-frontend node -e 'fetch("http://inkwell:3000/healthz",{signal:AbortSignal.timeout(5000)}).then(r=>process.exit(r.ok?0:1))' &&
  curl -fsS --max-time 10 "$BLOG_URL/" -o /dev/null
}
guard
health
for service in backend frontend; do
  test -s "/etc/inkwell-deploy/$service.curl"
  guard
  image="inkwell-$service:$sha"
  timeout 900 docker pull --platform linux/amd64 "$REGISTRY_PREFIX/$image"
  [[ $(docker image inspect -f '{{.Id}}' "$REGISTRY_PREFIX/$image") == "${!service}" ]]
  docker tag "${!service}" "localhost/$image"
done
guard
[[ $(head_sha) == "$release" ]]
if [[ ${STAGE_ONLY:-1} != 0 ]]; then echo "Verified $sha, staging only"; exit 0; fi
# A failed or interrupted switch must never be retried blindly by the timer.
echo "$release" >pending
for service in backend frontend; do
  [[ $(head_sha) == "$release" ]]
  if [[ $(inspect "$service" '{{.Image}}') == "${!service}" ]]; then continue; fi
  printf '{"ref":"refs/heads/%s","after":"%s","repository":{"full_name":"%s","clone_url":"https://github.com/%s.git","html_url":"https://github.com/%s"}}' \
    "$branch" "$release" "$repo" "$repo" "$repo" |
    curl --config "/etc/inkwell-deploy/$service.curl" --proto '=https' --max-time 90 -fsS \
      -H 'Content-Type: application/json' -H 'X-GitHub-Event: push' --data-binary @- -o /dev/null
  for ((i=0;i<90;i++)); do
    if [[ $(inspect "$service" '{{.Image}}' 2>/dev/null) == "${!service}" ]] && health; then break; fi
    sleep 3
  done
  [[ $i -lt 90 ]] || { echo "Health check failed: $service"; exit 1; }
done
health
mv pending current
