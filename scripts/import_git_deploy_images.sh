#!/usr/bin/env bash
# Import a verified Actions archive for this checkout's two production Dockerfiles.
set -euo pipefail

if [[ $# != 2 || ! $2 =~ ^[[:xdigit:]]{64}$ ]]; then
  echo "Usage: $0 IMAGE_BUNDLE GITHUB_ARTIFACT_SHA256" >&2
  exit 2
fi

bundle=$1
expected=$2
root=$(cd "$(dirname "$0")/.." && pwd)
services=(backend frontend)
files=("$root/Dockerfile" "$root/frontend/Dockerfile")
images=()
for i in 0 1; do
  image=$(sed -n 's/^FROM localhost\///p' "${files[i]}")
  if [[ ! $image =~ ^inkwell-${services[i]}:[0-9a-f]{40}$ ]]; then
    echo "Invalid image pin in ${files[i]}" >&2
    exit 1
  fi
  images+=("$image")
done
if [[ ${images[0]#*:} != "${images[1]#*:}" ]]; then
  echo "Frontend and backend must use the same source commit" >&2
  exit 1
fi

actual=$(sha256sum < "$bundle")
if [[ ${actual%% *} != "$expected" ]]; then
  echo "Archive checksum differs from the GitHub artifact digest" >&2
  exit 1
fi
platform=$(docker version --format '{{.Server.Os}}/{{.Server.Arch}}')
# Check the archive itself, even if a previous import already put these tags in Docker.
python3 - "$bundle" "${images[@]}" "$platform" <<'PY'
import json
import sys
import tarfile

bundle, backend, frontend, platform = sys.argv[1:]
with tarfile.open(bundle, "r:gz") as archive:
    manifests = json.load(archive.extractfile("manifest.json"))
    by_tag = {tag: entry for entry in manifests for tag in entry["RepoTags"]}
    for tag in (backend, frontend):
        if tag not in by_tag:
            sys.exit(f"Archive is missing {tag}")
        config = json.load(archive.extractfile(by_tag[tag]["Config"]))
        if f"{config['os']}/{config['architecture']}" != platform:
            sys.exit(f"{tag} does not match Docker platform {platform}")
PY
docker image load --input "$bundle"
for image in "${images[@]}"; do
  docker image tag "$image" "localhost/$image"
done
