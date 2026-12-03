# Repository mirrors and synchronization

Jeumpa is intended to have mirrors on GitHub, GitLab, and Codeberg.
A mirror is valid only when the intended refs and commit histories have
been reconciled; similar repository names do not prove synchronization.

## Observed state (2026-12-03)

| Service | Repository | Observed state |
|---|---|---|
| GitHub | `github.com/mulkymalikuldhrs/jeumpa` | public; read, written and re-read on 2026-12-03; `main` was `cc83171` for the Gate 2 abstain push and moves with each push, so re-read it with `git ls-remote` instead of assuming a ref |
| GitLab | `gitlab.com/mulkymalikuldhr/jeumpa` | not publicly readable: `git ls-remote` asks for credentials and the project does not appear in the public project listing, so its refs are unverified |
| Codeberg | `codeberg.org/mulkymalikuldhr/jeumpa` | not publicly readable: same credential prompt, and the repository is absent from the public repository listing, so its refs are unverified |

Earlier revisions of this file stated that GitLab `main` was at
`ac5cefa7` and that GitHub was behind it. That claim could not be
reproduced on 2026-12-03 and has been replaced by the observations
above. Mirror contents are only asserted when a ref can actually be read.

Do not force-push one mirror over another. Reconcile changes and confirm
the intended source of truth before mirror synchronization.

## Safe synchronization

`scripts/sync-remotes.sh` performs the whole sequence with three modes:

```bash
GH_TOKEN=... GL_TOKEN=... CB_TOKEN=... scripts/sync-remotes.sh main --check
GH_TOKEN=... GL_TOKEN=... CB_TOKEN=... scripts/sync-remotes.sh main --dry-run
GH_TOKEN=... GL_TOKEN=... CB_TOKEN=... scripts/sync-remotes.sh main
```

`--check` only fetches and reports how far each mirror is behind.
`--dry-run` prints the push commands without sending them. The default
mode pushes, then re-fetches and verifies that each mirror reports the
local `HEAD` hash.

The script:

1. keeps separate `github`, `gitlab`, and `codeberg` remotes and never
   repoints `origin`;
2. refuses a mirror whose branch contains commits that are not in the
   local history, listing those commits instead of rewriting them;
3. never passes `--force` or `--force-with-lease`;
4. fails with a non-zero status when a mirror cannot be read or does not
   match after the push.

Manual equivalent, if you prefer not to use the script:

```bash
git fetch <remote> main
git merge-base --is-ancestor <remote>/main HEAD || echo "reconcile first"
git push <remote> HEAD:refs/heads/main
git ls-remote <remote> refs/heads/main
```

Never put tokens in remote URLs, scripts, commits, logs, or chat. Read
credentials from a secret manager or process environment. If a credential
is exposed, revoke/rotate it at the issuing service.
