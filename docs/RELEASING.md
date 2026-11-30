# Releasing

horizon-gpui is released as git tags, not on crates.io (every crate keeps `publish = false`). Apps depend on a tag:

```toml
horizon = { git = "https://github.com/horizon-loop/horizon-gpui", tag = "vX.Y.Z" }
```

A tag that apps resolve must never change, so a release is checked before it is tagged and fixed forward after.

## Steps

1. **Bump the version** in one place, `[workspace.package]` in the root `Cargo.toml`. Every crate and sample takes it
   with `version.workspace = true`. Run `cargo build --workspace` so `Cargo.lock` picks up the new version, then
   update the tag in the README's Install section. Merge that to `main`.
2. **CI is green on that commit of `main`** (`.github/workflows/ci.yml`: clippy with `-D warnings`, build, test and
   `samples/hello` on macOS, all `--locked`; RustSec advisories with `cargo deny check advisories` and `deny.toml`;
   the Linux job as configured there). The code is formatted by hand, not by rustfmt, so there is no format check.
3. **Tag the commit on `main`**, annotated, named `v` + the version, as your `@horizonloop.com` identity. Only admins
   can create tags matching `v*` (a repository ruleset). The tagger field is permanent and public, so check the
   identity git will use in this clone first: `git var GIT_COMMITTER_IDENT` must show the `@horizonloop.com` email
   (a global `~/.gitconfig` may hold another one; set `user.email` in this clone or with an `includeIf` for its
   folder).

   ```sh
   git switch main && git pull --ff-only
   git var GIT_COMMITTER_IDENT   # must be ...@horizonloop.com
   git tag -a vX.Y.Z -m "horizon-gpui vX.Y.Z"
   git push origin vX.Y.Z
   ```

4. **Watch the release workflow**, then publish the GitHub release with the `Cargo.toml` line above.

## What `release.yml` checks

On every pushed tag matching `v[0-9]+.[0-9]+.[0-9]+`, with no secrets:

1. The tag equals `v` + the `[workspace.package]` version, and every crate under `crates/` and `samples/` takes the
   workspace version.
2. The tagged commit is an ancestor of `origin/main`.
3. The tag is annotated, its tagger email ends in `@horizonloop.com`, and so do the tagged commit's author and
   committer emails (the committer may also be `noreply@github.com`, for a commit merged in the GitHub web UI). The
   log names which field failed, not the email. The check is a backstop: by the time it fails the tag is public, so
   check the identity before tagging (step 3).
4. On macOS, a fresh crate outside the repo, holding `samples/hello`'s `main.rs` and depending on
   `horizon = { git = "<this repo>", tag = "<the tag>" }`, builds with the pinned toolchain, and its graph holds
   exactly one `gpui-pre`. That is the path an app takes: a git dependency ignores this repo's `Cargo.lock`, so it also
   proves the exact pins still resolve.

## When something is wrong

- The workflow fails before anyone used the tag (minutes after pushing it): delete the tag, fix on `main`, tag again.
- Anything found later: never move or delete a tag that may have been used. Fix on `main` and release the next patch
  version (`vX.Y.Z+1`).
