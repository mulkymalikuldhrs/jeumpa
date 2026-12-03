# Repository mirrors and synchronization

Jeumpa is intended to have mirrors on GitHub, GitLab, and Codeberg.
A mirror is valid only when the intended refs and commit histories have
been reconciled; similar repository names do not prove synchronization.

| Service | Repository | Observed state |
|---|---|---|
| GitHub | `github.com/mulkymalikuldhrs/jeumpa` | `main` is behind the GitLab snapshot inspected on 2026-12-03 |
| GitLab | `gitlab.com/mulkymalikuldhr/jeumpa` | active working repository; `main` was at `ac5cefa7` when inspected |
| Codeberg | `codeberg.org/mulkymalikuldhr/jeumpa` | not verified in this change |

The GitHub `main` inspected on 2026-12-03 pointed to
`16049f86`, while GitLab `main` pointed to `ac5cefa7`. They are not
the same commit. Do not force-push one over the other. Reconcile changes
and confirm the intended source of truth before mirror synchronization.

## Safe synchronization

1. Review and merge the documentation change on the authoritative branch.
2. Fetch all remotes and compare commit ancestry and file changes.
3. Resolve divergence without discarding commits.
4. Push only the reconciled branch to each mirror.
5. Verify refs with `git ls-remote`; matching hashes are required only
   when mirrors are intended to represent the exact same branch state.

Never put tokens in remote URLs, scripts, commits, logs, or chat. Read
credentials from a secret manager or process environment. If a credential
is exposed, revoke/rotate it at the issuing service.
