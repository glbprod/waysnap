# Releasing waysnap

Pushing a `vX.Y.Z` tag starts `.github/workflows/release.yml`. On a Debian
trixie arm64 runner it runs the tests, builds the `.deb` and publishes the
GitHub release `waysnap vX.Y.Z`, with the `.deb`, `SHA256SUMS` and notes
taken from the CHANGELOG.

## 1. Prepare the release branch

From an up-to-date `master`:

```sh
git switch master && git pull --ff-only
git switch -c release/X.Y.Z
```

- **`Cargo.toml`**: set `version = "X.Y.Z"`, then run `cargo build` so that
  `Cargo.lock` follows. CI builds with `--locked`, so a stale lock fails.
- **`README.md`**: update the package name `waysnap_X.Y.Z-1_arm64.deb` in the
  install instructions.
- **`CHANGELOG.md`**: write the section and **date it with the day you tag**:

  ```markdown
  ## X.Y.Z — YYYY-MM-DD

  ### Added
  - …

  ### Fixed
  - …
  ```

  The separator is an em dash (`—`). The section is copied word for word into
  the release notes, so write it for users. The release job **stops before
  building** if the tag has no `## X.Y.Z — YYYY-MM-DD` section: `unreleased`,
  `TBD` or no section at all fail.
- **`rc.xml.demo`**: if the generated block changed, replace the part between
  `<!-- waysnap: … -->` and `<!-- end waysnap -->` with the output of
  `cargo run -q -- show-config`.

`tests/packaging.rs` checks that the README and the CHANGELOG mention the
version in `Cargo.toml`.

## 2. Check locally

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --no-default-features -- -D warnings
cargo test
cargo test --no-default-features
make deb
dpkg-deb -I target/debian/waysnap_X.Y.Z-1_arm64.deb   # Depends
dpkg-deb -c target/debian/waysnap_X.Y.Z-1_arm64.deb   # only /usr/bin and /usr/share/doc/waysnap
```

Never test against your real `~/.config/labwc/rc.xml`: use a temporary
`XDG_CONFIG_HOME`, or a nested labwc with its own configuration folder.

## 3. Merge, then tag

Open the pull request and merge it. Then tag the merge commit on `master`:

```sh
git switch master && git pull --ff-only
git tag -a vX.Y.Z -m "waysnap X.Y.Z"
git push origin vX.Y.Z
```

The tag must match the version in `Cargo.toml`. Nothing checks this: a
mismatch publishes a `.deb` whose name does not match the tag.

## 4. After the workflow

- Check the release page: title `waysnap vX.Y.Z`, the CHANGELOG notes, then
  the install instructions, with `waysnap_X.Y.Z-1_arm64.deb` and `SHA256SUMS`
  attached.
- If the job failed **before publishing** (for example, the CHANGELOG was not
  dated), fix it on `master` through a pull request, then move the tag:

  ```sh
  git push origin :refs/tags/vX.Y.Z
  git tag -d vX.Y.Z
  # then step 3 again, on the new merge commit
  ```

  Do not move a tag once its release is published: release a new version
  instead.
