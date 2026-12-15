# Releasing

A release publishes the crate `ingame-overlay` to crates.io and creates a GitHub release. The pipeline (`.github/workflows/release.yml`) does the work; the maintainer prepares the version and pushes a tag.

> **Not released yet.** ingame-overlay has never been published. The first release to crates.io needs the maintainer's explicit go-ahead; until then Mumcord uses it as a git dependency pinned to a commit. Nobody pushes a version tag before that.

## Steps for a release

1. **Set the version** in `Cargo.toml` (`version = "X.Y.Z"`).
2. **Update `CHANGELOG.md`:** rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` and put a new, empty `## [Unreleased]` above it. The text of the `[X.Y.Z]` section becomes the notes of the GitHub release.
3. **Commit** (`chore: release X.Y.Z`), push to `main` and wait for CI to be green.
4. **Rehearse** (optional, recommended): Actions → Release → Run workflow, leave `dry_run` switched on. This checks and packages everything and publishes nothing.
5. **Tag and push:** `git tag vX.Y.Z && git push origin vX.Y.Z`. The tag must sit on the release commit on `main`; the pipeline refuses a tag on any other commit. Pushing the tag starts the real release.
6. **Check the result:** the package on crates.io, the page on docs.rs, and the release on GitHub.

Published versions can never be replaced or removed from crates.io (only "yanked", which hides them from new users). If something is wrong after publishing, fix it and release the next patch version.

## What the pipeline does

1. **Check:** the tag sits on a commit of `main`, it equals the version in `Cargo.toml`, and `CHANGELOG.md` has a section for that version. Otherwise it stops before anything is published.
2. **Tests:** the complete CI checks on Linux, Windows and macOS (formatting, Clippy with and without the layer, tests, documentation, examples, the layer's exported symbols, minimum Rust version, licence and advisory check, package check).
3. **Publish to crates.io.** A version that is already on crates.io is skipped, so a release that stopped half-way can simply be run again (Actions → the failed run → Re-run failed jobs).
4. **GitHub release** for the tag, with the changelog section as notes.

The log of the publish job says in its first lines whether the run is a **dry run** or a **real publish**. A real publish only happens from a version tag: the `release` environment accepts version tags only, and the rehearsal runs in its own job outside that environment, without the permission to ask crates.io for a token.

## One-time setup (maintainer)

### The first release: a crates.io token

crates.io cannot set up Trusted Publishing for a package that does not exist yet (there is no "pending publisher" as on PyPI); its own guidance is to publish the first release by hand or with a token and to register Trusted Publishing afterwards ([crates.io development update, July 2025](https://blog.rust-lang.org/2025/07/11/crates-io-development-update-2025-07)). So the very first publish uses a crates.io API token. Once, before the first tag:

1. Make sure this repository can read the organisation secret `CARGO_REGISTRY_TOKEN` (organisation Settings → Secrets and variables → Actions → the secret → repository access → add `ingame-overlay`). If there is no such secret, create a crates.io API token with the scopes `publish-new` and `publish-update` and store it there (or as a secret of the `release` environment of this repository).
2. Run the rehearsal (Actions → Release → Run workflow, `dry_run` on) and check that it is green.
3. Push the tag of the first version. The publish job uses the token because the secret is readable.

### After the first release: Trusted Publishing

With Trusted Publishing, crates.io accepts a publish because it comes from this repository's release workflow; no stored token is needed. Register it once:

1. On crates.io open the package → Settings → Trusted Publishing → Add → GitHub.
2. Fill in: repository owner `Mumcord`, repository name `ingame-overlay`, workflow filename `release.yml`, environment `release`.
3. Take this repository off the organisation secret `CARGO_REGISTRY_TOKEN` (organisation Settings → Secrets and variables → Actions → the secret → repository access), or delete the secret and revoke the token on crates.io if nothing else uses it.

From then on the pipeline asks crates.io for a token that is valid for 30 minutes on each release. As long as this repository can read the secret `CARGO_REGISTRY_TOKEN`, the pipeline uses it instead.

It is also worth adding a second owner to the package on crates.io (package → Settings → Owners), so that it does not depend on one account.
