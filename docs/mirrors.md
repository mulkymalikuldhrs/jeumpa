# Repository mirrors and synchronization

Jeumpa is intended to have mirrors on GitHub, GitLab, and Codeberg.
A mirror is valid only when the intended refs and commit histories have
been reconciled; similar repository names do not prove synchronization.

## Observed state (2026-12-08)

Reads and pushes on 2026-12-08:

- **GitHub** `github.com/mulkymalikuldhrs/jeumpa`: `main` was pushed from
  this worktree at `84fc1b3` (`feat(stats): measure split variance and
  paired model differences`) and read back at the same hash with
  `git ls-remote`.
- **Codeberg** `codeberg.org/mulkymalikuldhr/jeumpa`: accepted the
  additive ref `stats-split-variance` at `84fc1b3`, and its `main` was at
  `92032e2`, the commit that was GitHub `main` before this push. That
  `main` is an ancestor of `84fc1b3`, so it can be fast-forwarded without
  force; the 2026-12-04 read of `207eb14` no longer describes this mirror,
  which means the two `main` branches were reconciled after that read by
  someone other than this change.
- **GitLab** `gitlab.com/mulkymalikuldhr/jeumpa`: **not read**. The
  personal access token available to this worktree was rejected on both
  `ls-remote` and `push` (`HTTP Basic: Access denied ... incorrect,
  expired, or improperly scoped`), so no GitLab ref is asserted here. An
  expired or mis-scoped credential is an access problem, not evidence that
  the repository is gone; rotate the token and re-read before claiming
  synchronization.

The hashes above move with every push, including the commit that adds
this paragraph, so re-read with `git ls-remote` instead of quoting them.

## Observed state (2026-12-04)

Authenticated `git ls-remote --heads` reads on 2026-12-04 returned:

- **GitHub** `github.com/mulkymalikuldhrs/jeumpa`: `main` `10fc9d7`,
  `gate2-ood-seed-sweep` `ff99cb8`, `gate3-replay-offline` `f85762f`.
- **GitLab** `gitlab.com/mulkymalikuldhr/jeumpa`: `main` `207eb14`,
  `gate2-ood-seed-sweep` `ff99cb8`, `gate3-replay-offline` `f85762f`,
  plus `docs/probability-first-40m` `6eaa5df`,
  `docs/review-findings-contract-alignment` `7e8efb0`, and
  `docs/review-findings-hardening` `2ccbf8d`.
- **Codeberg** `codeberg.org/mulkymalikuldhr/jeumpa`: the same six refs
  and hashes as GitLab.

These hashes are a snapshot. `gate3-replay-offline` moves with every
push, including the commit that adds this paragraph, so re-read with
`git ls-remote` instead of quoting a hash from this file.

Neither GitLab nor Codeberg can be read anonymously; both were read
with credentials supplied through an askpass helper, never through a
remote URL, file or log.

### `main` is divergent, not merely behind

`git merge-base --is-ancestor` says GitLab/Codeberg `main` (`207eb14`)
is **not** an ancestor of GitHub `main` (`10fc9d7`). GitHub `main` has
30 commits the mirrors lack (Gates 1–3 work); the mirror `main` has 28
commits GitHub lacks, including `jeumpa-aceh`, the causal-attention
work, and `train/kaggle/runner.py`. Codeberg now reports the same
hashes as GitLab, so its `main` appears to track GitLab rather than
GitHub.

Therefore `main` was **not** pushed to either mirror: a plain push is
rejected as non-fast-forward and the only ways through would be a force
push or discarding history, both of which this file forbids. Aligning
`main` needs a deliberate reconciliation — decide the source of truth,
then merge the missing commits in — not a mirror push.

What was synchronized on 2026-12-04: the two additive refs
`gate3-replay-offline` (`f85762f`) and `gate2-ood-seed-sweep`
(`ff99cb8`) were created on both mirrors, with no force and no commit
removed. Codeberg rejected the second one as already present, which
matches the hashes above.

Earlier revisions stated that GitLab `main` was at `ac5cefa7`, that
GitHub was behind it, and later that both mirrors were unreadable. Those
claims are superseded by the reads above. Mirror contents are only
asserted when a ref can actually be read.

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
