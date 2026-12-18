# Repository mirrors and synchronization

Jeumpa is intended to have mirrors on GitHub, GitLab, and Codeberg.
A mirror is valid only when the intended refs and commit histories have
been reconciled; similar repository names do not prove synchronization.

## Observed state (2026-12-18, release 0.4.0)

The 0.4.0 release commit (`aba4105`, version bumped from 0.3.0 to 0.4.0
with the Ollama compatibility endpoints `HEAD /`, `GET /api/version`, and
`POST /api/show`, the pure risk gate in `jeumpa-market`, the contribution
guide, and the docs audit) and the annotated tag `v0.4.0` were pushed to
GitHub, GitLab, and Codeberg with plain fast-forward pushes and no force.
Codeberg returned one `cannot lock ref` error on the first attempt and then
accepted the retry with the same commit. Authenticated `git ls-remote`
reads returned the same `main` commit and the same annotated tag object
(`refs/tags/v0.4.0` -> `13a99db5…`, dereferenced commit `aba41054…`) on all
three hosts. The hash is not pinned for `main` here, because the commit
that records this paragraph moves `main` once more; re-read with
`git ls-remote --heads` and `git ls-remote --tags ... 'v0.4.0*'` and compare
with `git rev-parse HEAD`.

## Observed state (2026-12-15, release 0.3.0)

The 0.3.0 release commit (`b265881`, version bumped from 0.2.0 to 0.3.0
for the concurrent HTTP server and the rule-based action loop) and the
annotated tag `v0.3.0` were pushed to GitHub, GitLab, and Codeberg with a
plain fast-forward push and no force. Authenticated `git ls-remote` reads
returned the same `main` commit and the same annotated tag object
(`refs/tags/v0.3.0` and its dereferenced commit) on all three hosts. The
hash is not pinned for `main` here, because the commit that records this
paragraph moves `main` once more; re-read with `git ls-remote --heads` and
`git ls-remote --tags ... 'v0.3.0*'` and compare with `git rev-parse HEAD`.

## Observed state (2026-12-15, finalization)

Two more commits were pushed to GitHub, GitLab, and Codeberg with a plain
fast-forward push (`ae9e63b..1372805`) and no force: `1f1ffb3` (correct
Gate 7 claims in three documents after the audit) and `1372805` (HTTP
latency measurement, harness, script, and evidence in
`runs/029-http-latency/`). Authenticated `git ls-remote` reads returned the
same `main` on all three hosts as `git rev-parse HEAD`. The hash is not
pinned here, because the commit that records this paragraph moves `main`
once more; re-read with `git ls-remote --heads` and compare with
`git rev-parse HEAD`.

## Observed state (2026-12-15, self-training and comparator evidence)

Two commits were pushed to GitHub, GitLab, and Codeberg with a plain
fast-forward push (`176d68b..f65582e`) and no force: `c0a0c88` (offline
self-training loop) and `f65582e` (`/v1/decide`, comparator evidence, CLI
latency in READMEs). Authenticated `git ls-remote --heads` reads returned
`f65582e` for `refs/heads/main` on all three hosts. The hash is not pinned
here, because the commit that records this paragraph moves `main` once
more; re-read with `git ls-remote --heads` and compare with
`git rev-parse HEAD`.

## Observed state (2026-12-13, release 0.2.0)

The 0.2.0 release commit and tag `v0.2.0` were pushed to GitHub, GitLab,
and Codeberg with a plain fast-forward push. Each host was then read back
with authenticated `git ls-remote`; all three reported the same `main`
commit and the same tag object. No force push was used. The hash itself is
not pinned here, because the commit that records this paragraph moves
`main` once more: re-read with

```bash
git ls-remote --heads github gitlab codeberg
git ls-remote --tags  github gitlab codeberg 'v0.2.0*'
```

and compare with `git rev-parse HEAD`.

## Observed state (2026-12-10)

After the documentation pass was pushed on 2026-12-10, authenticated
`git ls-remote` reads returned the same `main` on all three hosts:

- **GitHub** `github.com/mulkymalikuldhrs/jeumpa`.
- **Codeberg** `codeberg.org/mulkymalikuldhr/jeumpa`.
- **GitLab** `gitlab.com/mulkymalikuldhr/jeumpa`, with `HEAD` at
  `refs/heads/main`.

GitHub and GitLab each took a fast-forward from `ff4936d`; no force push
was used. The branch `gate3-replay-offline` was read with `git ls-remote`
that day and was `414da23` on `origin`, GitHub, GitLab, and Codeberg, the
same commit the local ref holds; it is an ancestor of `main`. Codeberg answered one `cannot lock ref` error, then reported
"Everything up-to-date" on the retry and read back at the same commit, so
all three hosts agree. This file does not pin the new hash: the commit
that records the read moves `main` once more. Re-read with
`git ls-remote --heads` instead of quoting a hash from here.

## Observed state (2026-12-09)

Authenticated reads on 2026-12-09 returned `ff4936d` on all three hosts.
GitLab `main` was at `92032e2` and fast-forwarded `92032e2..ff4936d`, and
`HEAD` there points at `refs/heads/main`. The GitLab token available to
this worktree was accepted on both `ls-remote` and `push`, so the
2026-12-08 rejection no longer applies.

## Observed state (2026-12-08, after the `main` reconciliation)

Reads on 2026-12-08, after `main` on GitHub and Codeberg was brought to the
same commit:

- **GitHub** `github.com/mulkymalikuldhrs/jeumpa`: `main` `a1df65f`,
  `gate3-replay-offline` `414da23`, `gate2-ood-seed-sweep` `ff99cb8`,
  `docs/probability-first-40m` `6eaa5df`,
  `docs/review-findings-contract-alignment` `7e8efb0`,
  `docs/review-findings-hardening` `2ccbf8d`.
- **Codeberg** `codeberg.org/mulkymalikuldhr/jeumpa`: `main` `a1df65f`
  (identical to GitHub), `gate3-replay-offline` `414da23`,
  `gate2-ood-seed-sweep` `ff99cb8`, the same three `docs/` refs, plus
  `stats-split-variance` `a1df65f`.
Later on 2026-12-08, `main` advanced again with the Fase 5 split commit
(`a17d4f6`) and a documentation-consistency commit; both were pushed to
GitHub and Codeberg and read back with `git ls-remote`. Re-read the hashes
instead of quoting any from this file, because every push moves `main`.

- **GitLab** `gitlab.com/mulkymalikuldhr/jeumpa`: not read on 2026-12-08;
  the token available then was rejected on both `ls-remote` and `push`
  (`HTTP Basic: Access denied ... incorrect, expired, or improperly
  scoped`), so no GitLab ref was asserted. **Superseded on 2026-12-09:** the
  token was accepted, and `main` is now the same commit as the other two
  hosts (see the 2026-12-09 section above).

### What "reconciled" means here

`main` is the same commit on GitHub and Codeberg, and `gate3-replay-offline`
(`414da23`, `feat(data): pin the Bitstamp 1-minute dataset and its cleaning
counts`, 2026-12-06) is **inside** that history: 11 commits behind `main`
and 0 commits ahead of it (`git rev-list --count` both ways). So the gate 3
branch is an ancestor of `main`, not a parallel line that needs a merge, and
the divergence described in the 2026-12-04 section no longer applies to
these two hosts. The `main` history was brought forward without a force
push; the Codeberg `main` fast-forward `92032e2..a1df65f` is recorded above.

GitLab was the exception on 2026-12-08: no ref could be read then, so
nothing was claimed about its `main` or `gate3-replay-offline`. On
2026-12-09 GitLab was read and its `main` fast-forwarded to the same
commit, so all three hosts now agree.

The hashes above are a snapshot taken before the commit that adds this
paragraph, which itself moves `main` by one commit. Re-read with
`git ls-remote --heads` instead of quoting a hash from this file.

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

### `main` was divergent, not merely behind (superseded for GitHub and Codeberg)

Note (2026-12-08): this subsection records the 2026-12-04 read and is kept
for history. GitHub and Codeberg `main` now point at the same commit and
`gate3-replay-offline` is an ancestor of it, so the divergence described
here no longer applies to those two hosts; the GitLab half was verified
on 2026-12-09, when GitLab `main` reached the same commit.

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
