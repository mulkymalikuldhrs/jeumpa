#!/usr/bin/env bash
# Push the current branch to all three mirrors.
# Tokens are read from the environment and never written into the repo.
set -euo pipefail

branch="${1:-main}"

: "${GH_TOKEN:?set GH_TOKEN for github.com}"
: "${GL_TOKEN:?set GL_TOKEN for gitlab.com}"
: "${CB_TOKEN:?set CB_TOKEN for codeberg.org}"

# askpass runs as a separate process; it only sees exported variables.
export GH_TOKEN GL_TOKEN CB_TOKEN

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# make_askpass <login> <token-var> <tag> -> prints the script path
make_askpass() {
  local login="$1" var="$2" path="$tmp/askpass-$3"
  {
    printf '#!/bin/sh\n'
    printf 'case "$1" in\n'
    printf '  *sername*) echo "%s" ;;\n' "$login"
    printf '  *) echo "$%s" ;;\n' "$var"
    printf 'esac\n'
  } > "$path"
  chmod +x "$path"
  printf '%s' "$path"
}

ensure_remote() {
  local name="$1" url="$2"
  if git config --get "remote.$name.url" >/dev/null; then
    git remote set-url "$name" "$url"
  else
    git remote add "$name" "$url"
  fi
}

ensure_remote github  https://github.com/mulkymalikuldhrs/jeumpa.git
ensure_remote origin  https://gitlab.com/mulkymalikuldhr/jeumpa.git
ensure_remote codeberg https://codeberg.org/mulkymalikuldhr/jeumpa.git

ap_github="$(make_askpass x-access-token GH_TOKEN gh)"
ap_gitlab="$(make_askpass oauth2 GL_TOKEN gl)"
ap_codeberg="$(make_askpass mulkymalikuldhr CB_TOKEN cb)"

push() {
  local remote="$1" askpass="$2"
  printf '==> %s\n' "$remote"
  GIT_ASKPASS="$askpass" GIT_TERMINAL_PROMPT=0 \
    git push "$remote" "HEAD:refs/heads/$branch"
}

push origin "$ap_gitlab"
push codeberg "$ap_codeberg"
push github "$ap_github"

printf '\nDone. Verify with:\n'
printf '  git ls-remote origin refs/heads/%s\n' "$branch"
printf '  git ls-remote codeberg refs/heads/%s\n' "$branch"
printf '  git ls-remote github refs/heads/%s\n' "$branch"
