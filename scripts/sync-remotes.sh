#!/usr/bin/env bash
# Push the current branch to the GitHub, GitLab, and Codeberg mirrors.
#
# Tokens are read from the environment and never written into the repo:
#   GH_TOKEN  github.com    GL_TOKEN  gitlab.com    CB_TOKEN  codeberg.org
#
# Usage:
#   scripts/sync-remotes.sh [branch]            # fetch, preflight, push, verify
#   scripts/sync-remotes.sh [branch] --check    # fetch and compare only
#   scripts/sync-remotes.sh [branch] --dry-run  # preflight, show push commands
#
# Safety rules:
# - never force-push;
# - refuse to push when the remote branch has commits that are not in the
#   local history (that would require discarding commits or rewriting refs);
# - never repoint `origin`.
set -euo pipefail

branch="main"
mode="push"
for arg in "$@"; do
  case "$arg" in
    --check) mode="check" ;;
    --dry-run) mode="dry-run" ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) branch="$arg" ;;
  esac
done

: "${GH_TOKEN:?set GH_TOKEN for github.com}"
: "${GL_TOKEN:?set GL_TOKEN for gitlab.com}"
: "${CB_TOKEN:?set CB_TOKEN for codeberg.org}"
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

ensure_remote github   https://github.com/mulkymalikuldhrs/jeumpa.git
ensure_remote gitlab   https://gitlab.com/mulkymalikuldhr/jeumpa.git
ensure_remote codeberg https://codeberg.org/mulkymalikuldhr/jeumpa.git

ap_github="$(make_askpass x-access-token GH_TOKEN gh)"
ap_gitlab="$(make_askpass oauth2 GL_TOKEN gl)"
ap_codeberg="$(make_askpass mulkymalikuldhr CB_TOKEN cb)"

auth() {
  local askpass="$1"; shift
  GIT_ASKPASS="$askpass" GIT_TERMINAL_PROMPT=0 "$@"
}

status=0

for remote in github gitlab codeberg; do
  case "$remote" in
    github) askpass="$ap_github" ;;
    gitlab) askpass="$ap_gitlab" ;;
    codeberg) askpass="$ap_codeberg" ;;
  esac

  printf '==> %s\n' "$remote"

  if ! auth "$askpass" git fetch --quiet "$remote" "+refs/heads/$branch:refs/remotes/$remote/$branch"; then
    printf '   unreachable: cannot fetch %s/%s (missing access or repository)\n' "$remote" "$branch"
    status=1
    continue
  fi

  remote_ref="refs/remotes/$remote/$branch"

  # A remote branch with commits missing locally cannot be fast-forwarded.
  if ! git merge-base --is-ancestor "$remote_ref" HEAD; then
    printf '   REFUSED: %s has commits that are not in HEAD; refusing to rewrite or discard them\n' "$remote"
    printf '   commits only on %s:\n' "$remote"
    git log --oneline "HEAD..$remote_ref" | sed 's/^/     /'
    printf '   reconcile these first; this script never force-pushes\n'
    status=1
    continue
  fi

  ahead="$(git rev-list --count "$remote_ref..HEAD")"
  printf '   %s/%s is %s commit(s) behind, 0 ahead\n' "$remote" "$branch" "$ahead"

  if [ "$mode" = "check" ]; then
    [ "$ahead" = "0" ] || status=1
    continue
  fi

  if [ "$mode" = "dry-run" ]; then
    printf '   would run: git push %s HEAD:refs/heads/%s\n' "$remote" "$branch"
    continue
  fi

  if [ "$ahead" = "0" ]; then
    printf '   already up to date\n'
  else
    auth "$askpass" git push "$remote" "HEAD:refs/heads/$branch"
  fi

  auth "$askpass" git fetch --quiet "$remote" "+refs/heads/$branch:refs/remotes/$remote/$branch"
  local_sha="$(git rev-parse HEAD)"
  remote_sha="$(git rev-parse "$remote_ref")"
  if [ "$local_sha" = "$remote_sha" ]; then
    printf '   verified: %s\n' "$local_sha"
  else
    printf '   MISMATCH: local %s, %s %s\n' "$local_sha" "$remote" "$remote_sha"
    status=1
  fi
done

exit "$status"
