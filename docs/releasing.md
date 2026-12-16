# Releasing qqlrs

A renderer release changes the Rust CLI and library. It does not deploy the
website or change the QQL algorithm version.

1. Review on the version branch. Check the Cargo version and lockfile, run
   `cargo test --locked --release`, and run the [minted comparison](../compatibility/README.md).
   Check that every intentional fingerprint change has an explanation.
2. Merge the reviewed code into main. From the merged commit, run **Build CLI
   binaries** manually in GitHub Actions to test packaging before tagging.
3. Tag that commit with the Cargo version prefixed by `v` (for example
   `v0.2.0`). Pushing the tag builds the release archives. The workflow has
   read-only permissions and does not publish a release.
4. Download all four artifacts from the successful tag run. Unpack the Actions
   wrappers and retain the inner tar.gz or zip archives. Check that each
   contains the executable, README and all three license files. Verify the
   executable version and render a sample on each supported architecture.
5. Generate checksums with `shasum -a 256 qqlrs-*.tar.gz qqlrs-*.zip > SHA256SUMS`.
   Draft a GitHub Release for the existing tag. Attach the archives and
   SHA256SUMS. Include changes in render fidelity, the tested toolchain,
   links to reproduce the prior renderer and any signing limitations.
   Review the draft before publishing. The current builds are unsigned.
