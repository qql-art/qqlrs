# CLI releases

## Download and verify

Choose a ZIP from [GitHub Releases](https://github.com/qql-art/qqlrs/releases).
Use the version and platform in the filename to select the right download.

| Platform | Filename suffix |
| --- | --- |
| Apple Silicon | `aarch64-apple-darwin.zip` |
| Intel Mac | `x86_64-apple-darwin.zip` |
| Linux x86-64 with glibc 2.34 or newer and `libgcc_s.so.1` | `x86_64-unknown-linux-gnu.zip` |
| Windows x86-64 | `x86_64-pc-windows-msvc.zip` |

If your Linux distribution has an older glibc, [build from source](../README.md#getting-started) on that system.

Before extracting the ZIP, use a current [GitHub CLI](https://cli.github.com/)
to check its provenance. For example, for an Apple Silicon Mac running 0.2.0,
run the following from the download directory.

```sh
gh attestation verify qql-cli-v0.2.0-aarch64-apple-darwin.zip \
  --repo qql-art/qqlrs --deny-self-hosted-runners \
  --signer-workflow qql-art/qqlrs/.github/workflows/release.yml \
  --source-ref refs/tags/v0.2.0
```

For a stronger check, add `--source-digest` with the full commit SHA you
reviewed. You can verify the accompanying `SHA256SUMS` the same way.
The attestation connects the download to the tagged build. A checksum
on its own only detects changes relative to the checksum file.

Extract the ZIP into an empty folder and run `./qql-cli --help` there
(`.\qql-cli.exe --help` on Windows). Use that executable in place of
`./target/release/qql-cli` in the [examples](../README.md#getting-started).
These builds have no Apple Developer ID, notarization or Windows Authenticode
signature. If your OS blocks the binary, build from the reviewed source.

## Reproduce a build

Use a clean checkout of the tag and the native architecture above.
Match the hosted image, SDK and linker in the workflow logs as closely
as possible. Install Git, Python 3.9+, rustup and native linker tools.
Run the following in Bash (Git Bash on Windows) from the repository root.

```sh
rustup toolchain install "$(cat release/rust-version)" --profile minimal
python3 release/build.py
```

Compare the SHA-256 of the resulting ZIP in `dist/` against the verified
manifest. The script refuses to overwrite a previous archive. Cargo fetches
locked dependencies and builds with `--frozen`. The script fixes ZIP entry
order, timestamps, line endings for text files and file modes. It strips
debug information and remaps build paths.

Two fresh GitHub-hosted machines build each target without a shared build
cache. The workflow rejects differing ZIP bytes. This checks repeatability
within that run. Hosted images and platform SDKs change over time, so
rebuilding months later may produce different bytes. Different platforms
also produce different executables.

## Updating GitHub Actions

The workflows use full version tags. GitHub resolves them through
[`actions.lock`](../.github/workflows/actions.lock), which records each
commit and the IDs of its upstream repository and owner.

Install the generator with `gh extension install github/gh-actions-lock`.
After changing a workflow dependency, run `gh actions-lock` at the repository
root and commit the generated lockfile with the workflow. Review the diff
against the upstream release, including any changes to repository or owner
IDs. Run `gh actions-lock --verify` to check the pins without updating them.

## Maintainer checklist

1. Review the [workflow](../.github/workflows/release.yml), dependency
   changes and `actions.lock`. Confirm that both PR workflows pass.
   The `verified` Actions artifact is a rehearsal and expires after 14 days.
2. Before tagging, restrict creation, updates and deletion of `v*` tags to
   trusted release maintainers. Enable **immutable releases** in the repository
   settings. Confirm with an administrator's GitHub CLI account using
   `gh api repos/qql-art/qqlrs/immutable-releases --jq .enabled`.
   Keep admin credentials out of Actions.
3. Confirm that `Cargo.toml` contains the desired version. Tag the reviewed
   commit at the tip of `main` as `v<version>` and push that tag. Keep
   `main` stable until the draft is ready. The workflow rebuilds from the tag.
4. Check the **Release builds** run, both builds for each target, the
   packaged CLI render results and the attestation. Compare the draft's
   four ZIPs and checksum file with the verified artifact. Review the release
   notes and verify the source digest before publishing manually. Once
   published, corrections require a new version.
