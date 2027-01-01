# Release instructions

This page applies when you prepare, dry-run, or publish a release of codeint.

## Mandatory: boundaries

- Never publish a package, create a release, or push a tag without an Owner Decision for that exact action.
  See [security.md](./security.md#mandatory-forbidden-actions).
- Never create or edit a repository-root `CHANGELOG.md` file.
  Repository release notes live in the pull request body and the GitHub Release only.
  Published pub.dev packages (`sdks/dart/CHANGELOG.md` and any future `sdks/*/CHANGELOG.md`) keep a package changelog updated automatically by `cargo xtask prepare-release`; never edit those files by hand.
- Keep the exact same SemVer version in every manifest and SDK version file:
  - `Cargo.toml` (`[workspace.package].version` and internal `[workspace.dependencies]` `version = "={version}"` pins) and `Cargo.lock`
  - `crates/plugin-host/tests/fixtures/sample-plugin/Cargo.lock` and `crates/plugin-host/tests/fixtures/sample-metric-plugin/Cargo.lock` (`codeint-plugin-sdk` package version)
  - `npm/codeint/package.json` (`version` and all six `optionalDependencies`)
  - all six `npm/platforms/*/package.json` (`version`)
  - `sdks/dart/pubspec.yaml` (`version`)
  - `sdks/dart/lib/src/options.dart` (`codeintVersion`)
  - `sdks/dart/README.md` (`codeint: ^{version}`)
  - `sdks/dart/CHANGELOG.md` (`## {version}` heading)
  - any future `sdks/*/pubspec.yaml` (`version`) and its sibling `CHANGELOG.md` (`## {version}` heading)
  - `docs/reference.md` (the five tested CLI version assertions: `codeint --version`, `codeint init` `$schema`, `codeint init --adopt` workflow `version`, `codeint update --check`, and SARIF driver `version`)

`cargo xtask version-sync` checks that every manifest, workspace dependency pin, fixture plugin `Cargo.lock`, `scripts/publish-crates.sh` crate list and order, packaged `wit/` copy, `codeintVersion`, `sdks/dart/README.md`, sibling SDK changelog, and `docs/reference.md` version assertion agrees, and `cargo xtask merged-result` runs it on every pull request.

## One-time pub.dev bootstrap (Owner only)

Before automated tag publishing can publish the Dart `codeint` package to pub.dev, the Owner completes one manual bootstrap:

1. Run `dart pub publish` once locally from `sdks/dart` to register the `codeint` package on pub.dev.
2. In the pub.dev package admin settings for `codeint`, enable GitHub Actions OIDC trusted publishing for repository `avidianity/codeint` with tag pattern `v{{version}}`.

## One-time crates.io bootstrap (Owner only)

crates.io requires each crate to exist on the registry before Trusted Publishing can be configured.
Before automated tag publishing can publish the 20 Rust workspace crates (`codeint-model`, `codeint-plugin-sdk`, `codeint-config`, `codeint-git`, all twelve `codeint-lang-*` crates, `codeint-metrics`, `codeint-plugin-host`, `codeint-report`, and `codeint`), the Owner completes one manual bootstrap from the merged release commit with local `cargo login` credentials (no token is stored in GitHub).
Any newly added publishable crate requires the same one-time crates.io bootstrap and Trusted Publishing setup before pushing a release tag:

1. Run the resumable ordered publish script locally with rate-limit waiting enabled (crates.io caps brand-new crates at a burst of 5 then 1 every 10 minutes; the script skips versions already on crates.io so it can be re-run safely):

   ```sh
   bash scripts/publish-crates.sh --wait-on-rate-limit
   ```

2. On crates.io, open `Settings -> Trusted Publishing` for each of the 20 published crates, click `Add`, select `GitHub`, and enter:
   - Repository owner: `avidianity`
   - Repository name: `codeint`
   - Workflow filename: `release.yml`
   - Environment: `crates-io`

3. Ensure the `crates-io` GitHub Actions environment on `avidianity/codeint` restricts deployments to tags matching `v*`.

## Dry run on a branch

Run a dry run before you prepare a version or change the release workflow.

1. Draft the release notes and validate the manifests without changing files:

   ```sh
   cargo xtask prepare-release --version {version} --dry-run
   ```

2. Trigger the `release` workflow manually (`workflow_dispatch`) from the branch to build all six target archives, checksums, attestations, npm tarballs, Dart dry-run validation, and crates.io workspace packaging dry-run without publishing:

   ```sh
   gh workflow run release.yml --ref {branch}
   ```

Manual (`workflow_dispatch`) runs execute `verify`, `build`, `checksums-and-attestations`, `stage-npm`, `stage-dart`, and `stage-crates`.
They skip `publish-github-release`, `publish-npm`, `publish-pub`, and `publish-crates`.

## Step 1: version pull request

When the Owner asks for version `{version}`:

1. Start a branch `chore/release-{version}` from updated `main`.
2. Update every manifest, SDK version file, `sdks/dart/README.md`, sibling SDK changelog, `docs/reference.md` version assertions, `Cargo.lock`, and the two Wasm fixture plugin `Cargo.lock` files (`crates/plugin-host/tests/fixtures/sample-plugin/Cargo.lock` and `crates/plugin-host/tests/fixtures/sample-metric-plugin/Cargo.lock`), and draft the release notes from Conventional Commit subjects since the last `v*` tag:

   ```sh
   cargo xtask prepare-release --version {version}
   ```

3. Verify manifest agreement and whole-repository checks:

   ```sh
   cargo xtask version-sync --tag v{version}
   cargo xtask merged-result
   ```

4. Commit all updated files (`Cargo.toml`, `Cargo.lock`, the two Wasm fixture plugin `Cargo.lock` files, `npm/codeint/package.json`, `npm/platforms/*/package.json`, `sdks/dart/pubspec.yaml`, `sdks/dart/lib/src/options.dart`, `sdks/dart/README.md`, `sdks/dart/CHANGELOG.md`, and `docs/reference.md`) with `chore(release): prepare v{version}`.
5. Open a pull request to `main` that includes the drafted release notes and the [Evidence bundle](./review-and-merge.md#mandatory-evidence-bundle).
6. Wait for all required CI checks to pass and merge the pull request.

## Step 2: tag-triggered publishing

After the version pull request merges into `main`:

1. Ask the Owner for an explicit Decision to push the tag `v{version}` on the merged commit.
2. Wait for approval.
   Do not create or push the tag before the Owner approves that exact version.
3. Fetch `main`, create the tag on `origin/main`, and push it:

   ```sh
   git fetch origin main
   git tag v{version} origin/main
   git push origin v{version}
   ```

4. Pushing `v{version}` starts `.github/workflows/release.yml`:
   - `verify` runs `cargo xtask version-sync --tag v{version}` and refuses to publish when the tag, manifests, `codeintVersion`, or SDK changelogs disagree.
   - `verify` drafts `RELEASE_NOTES.md` from Conventional Commit subjects since the previous `v*` tag.
   - `build` compiles and verifies all six target archives in parallel: both `aarch64-apple-darwin` and cross-compiled `x86_64-apple-darwin` run on Apple Silicon `macos-15` runners with target-isolated Rust caches, while Linux (`ubuntu-24.04`, `ubuntu-24.04-arm`) and Windows (`windows-2025`, `windows-11-arm`) build natively.
     `scripts/verify-release-binary.sh` confirms exact Mach-O CPU architecture (`arm64` or `x86_64`) on macOS, runs the Intel macOS `--version` smoke test under Rosetta 2 (`arch -x86_64`), checks static linking on Linux musl targets, and asserts that every target reports `codeint {version}` matching the verified workspace version.
   - `checksums-and-attestations` writes `SHA256SUMS` and generates build provenance attestations.
   - `stage-npm` packs the six `@avidian/codeint-{os}-{arch}` platform tarballs and the `codeint` wrapper tarball.
   - `stage-dart` runs `dart pub get`, `dart analyze --fatal-infos`, and `dart pub publish --dry-run` in `sdks/dart` on both `workflow_dispatch` and `v*` tags, gating all publish jobs.
   - `stage-crates` runs `bash scripts/publish-crates.sh --dry-run` (`cargo publish --workspace --dry-run --locked`) on both `workflow_dispatch` and `v*` tags, gating all publish jobs.
   - `publish-github-release` creates the GitHub Release for `v{version}` with the drafted notes, the six archives, `SHA256SUMS`, `install.sh`, and `install.ps1`.
   - `publish-npm` publishes the six `@avidian/codeint-{os}-{arch}` platform packages first, then the `codeint` wrapper, using GitHub Actions OIDC Trusted Publishing (`id-token: write`, no `NPM_TOKEN` secret) with `--provenance --access public`.
   - `publish-pub` runs on `v*` tags after `publish-github-release` (so the release archives and `SHA256SUMS` are live before Dart users install the new version), using GitHub Actions OIDC trusted publishing (`id-token: write`, no pub.dev token secret) to run `dart pub get`, `dart analyze --fatal-infos`, `dart pub publish --dry-run`, and `dart pub publish --force` in `sdks/dart`.
   - `publish-crates` runs on `v*` tags in the `crates-io` environment using crates.io Trusted Publishing (`id-token: write`, `rust-lang/crates-io-auth-action`, no long-lived token secret) and `bash scripts/publish-crates.sh` to publish all 20 workspace crates in dependency order while skipping any crate version already on crates.io.
