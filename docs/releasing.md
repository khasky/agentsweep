# Releasing (maintainers)

The runbook for cutting a release: what to run, what the tag triggers, and what to do when a release comes out wrong. Contributors want [CONTRIBUTING.md](../CONTRIBUTING.md) instead — nothing here is needed to open a pull request.

## Before any release

`main` is the only branch releases are cut from, and every archive comes from a `v*` tag on it. Two things have to hold before you tag:

```bash
git status --short   # clean, except what you are about to release
git log --oneline    # the commits since the last tag say what the version will be
```

Rehearse the release build when a dependency or the build workflow changed — `smoke` builds in debug mode for the runner's own target, so the four release targets are unverified until a build runs:

```bash
gh workflow run "Build & Release" --ref main
```

A `workflow_dispatch` run builds all four platforms and keeps the archives as CI artifacts without publishing anything. Failing there costs a rerun; failing on a tag leaves a half-published release to clean up.

## The first release

The very first tag takes `--first-release`: it skips the bump and tags the version already in `package.json`, while still writing the changelog and creating the release commit:

```bash
pnpm release --first-release --dry-run
pnpm release --first-release
git push --follow-tags origin main
```

Because no earlier tag exists, this first `CHANGELOG.md` section spans the entire commit history: every `feat`, `fix`, `perf`, `refactor`, and `revert` commit appears, while `docs`, `style`, `test`, `build`, `ci`, and `chore` stay hidden. The `--dry-run` above prints that section without writing anything; to trim it, edit `CHANGELOG.md` and `git commit --amend` before pushing. A `CHANGELOG.md` committed by hand before this point is not a problem either — the `prechangelog` hook (`scripts/clear-changelog-seed.mjs`) empties a seed-only file so its header cannot end up duplicated.

The flag must not be reused — a second run would tag a version that already exists.

## A normal release

```bash
pnpm release --dry-run   # prints the computed version and changelog section, writes nothing
pnpm release
git push --follow-tags origin main
```

`pnpm release` ([`commit-and-tag-version`](https://github.com/absolute-version/commit-and-tag-version)) derives the next version from the Conventional Commits since the last `v*` tag — a breaking change bumps major, `feat` minor, anything else patch — and bumps it in **all three** version files in lockstep: `package.json`, `Cargo.toml`, and `Cargo.lock` (the last two through the custom updaters in `scripts/`). It then writes the `CHANGELOG.md` section, creates the `chore(release): <version>` commit, and tags it.

Override the derived version when it is wrong:

```bash
pnpm release --release-as minor
pnpm release --release-as 1.0.0
```

## What the tag triggers

Pushing the tag starts [`.github/workflows/build.yml`](../.github/workflows/build.yml). Only a `v*` tag (or a manual dispatch) reaches the `build` job — a push to `main` runs `smoke` alone.

| Job | Runs on | Does |
| --- | --- | --- |
| `pr-title` | pull requests | validates the title a squash merge will use as the commit message |
| `smoke` | pushes, PRs and tags | Biome and Vitest for `scripts/`, `cargo fmt`/`clippy`/`test` on Linux and Windows |
| `create-release` | `v*` tags, after `smoke` | creates the release as a draft |
| `build` | `v*` tags, `workflow_dispatch` | builds Windows x64, Linux x64, macOS ARM and macOS Intel; on a tag, uploads the archives to the draft |
| `finalize-release` | `v*` tags, after all four builds | writes the release notes from the version's `CHANGELOG.md` section |

The draft is never published automatically: check that all four archives are there, then publish it on the Releases page.

## What ends up on the release

Four archives, plus the two source archives GitHub attaches on its own:

```text
agentsweep-<version>-windows-x64.zip
agentsweep-<version>-linux-x64.tar.gz
agentsweep-<version>-macos-aarch64.tar.gz
agentsweep-<version>-macos-x64.tar.gz
```

## When a release comes out wrong

- **A build job failed:** fix the cause on `main`, then rerun the failed jobs of the tag's workflow run. `gh release upload --clobber` replaces any archive that was already there.
- **The release is wrong and still a draft:** delete the draft and the tag, fix `main`, and release again:

  ```bash
  gh release delete v<version> --yes
  git push origin :refs/tags/v<version>
  git tag -d v<version>
  ```

- **The release is already published:** leave it, and ship the fix as the next patch version. A published tag may already be installed, and moving it would hand two different binaries the same version.
