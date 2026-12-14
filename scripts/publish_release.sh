#!/usr/bin/env bash
set -euo pipefail
[[ $GITHUB_SHA =~ ^[a-f0-9]{40}$ && $BACKEND =~ ^sha256:[a-f0-9]{64}$ && $FRONTEND =~ ^sha256:[a-f0-9]{64}$ ]]
git fetch origin main release/git-deploy
[[ $(git rev-parse origin/main) == "$GITHUB_SHA" ]] || { echo "Superseded"; exit 0; }
previous=$(git rev-parse origin/release/git-deploy)
# Only carry the four deployment overrides and our manifest across releases.
base=$(git merge-base "$previous" "$GITHUB_SHA")
git diff --quiet "$base" "$previous" -- . ':(exclude)Dockerfile' ':(exclude)frontend/Dockerfile' \
  ':(exclude)Dockerfile.dockerignore' ':(exclude)frontend/Dockerfile.dockerignore' ':(exclude)deploy/images.lock' ||
  { echo "Review additional release-only changes before publishing"; exit 1; }
git checkout --detach "$GITHUB_SHA"
for file in Dockerfile frontend/Dockerfile; do
  service=backend
  if [[ "$file" == frontend/* ]]; then service=frontend; fi
  sed -n '1p' < <(git show "$previous:$file") | grep '^#' > "$file"
  printf 'FROM localhost/inkwell-%s:%s\n' "$service" "$GITHUB_SHA" >> "$file"
  git show "$previous:$file.dockerignore" > "$file.dockerignore"
  git add -f "$file" "$file.dockerignore"
done
mkdir -p deploy
printf '%s %s %s\n' "$GITHUB_SHA" "$BACKEND" "$FRONTEND" > deploy/images.lock
git add -f deploy/images.lock
git config user.name 'github-actions[bot]'
git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
parents=(-p "$previous")
if ! git merge-base --is-ancestor "$GITHUB_SHA" "$previous"; then parents+=(-p "$GITHUB_SHA"); fi
commit=$(git commit-tree "$(git write-tree)" "${parents[@]}" -m "deploy: stage $GITHUB_SHA for DockPanel [skip ci]")
[[ $(git ls-remote origin refs/heads/main | cut -f1) == "$GITHUB_SHA" ]] || exit 0
git push origin "$commit:refs/heads/release/git-deploy"
