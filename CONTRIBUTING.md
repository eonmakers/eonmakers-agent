# Contributing to EonMakers AI Agent

Thank you for helping to build EonMakers.

## Before you contribute

1. Open an issue to describe the problem or idea, especially for a large change.
2. Keep each pull request to one change. Explain what it does and how you checked it.
3. List any third-party code, images, models or other material you include, with its source and licence.
4. Leave out passwords, keys and personal information.

## Build and test

The agent's tools are one program, `eon`, written in Rust for Windows, macOS and Linux. Install [Rust](https://rustup.rs/), then:

```sh
cargo test
cargo install --path . --locked
eon skills install
```

To update, get the new source, then run the last two commands again. Windows also needs the C++ build tools that the Rust installer offers.

Instructions for AI agents are in `guides/`, and are built into the program. Keep each one short, and put limits and default values in the service or the code, not in the text. Tests run every command that a guide shows.

## Releases

Only publishing a GitHub release starts the release workflow. Tag the current tip of `dev` with a version such as `v0.1.0-beta.1` and select **Set as a pre-release** for beta. For production, tag the current tip of `main` with a stable version such as `v0.1.0` and publish a regular release. Branch pushes, tag pushes and drafts do not build binaries. The workflow checks the version and source commit, tests all five targets, and attaches the archives and SHA-256 checksums to the same release.

## The licence you grant

**You keep ownership of your contribution.** By submitting it to this repository, you grant Ntense AI Pty Ltd a **non-exclusive**, worldwide, perpetual, irrevocable, royalty-free licence to use, modify, distribute and commercialise it, and to license it to others on any terms.

Non-exclusive means you can still use your own contribution elsewhere and license it to anyone you choose.

Only contribute work you have the right to license. If your employer or anyone else owns rights in it, get their permission first. If you are under 18, a parent or guardian must agree.

This is a summary. Section 5 of the [licence](LICENSE) contains the full terms.

## Sharing a lesson, video, game or lab

Please don’t submit finished learning works here. They will be submitted through [EonMakers.com](https://eonmakers.com/) and have their own creator terms.

Questions? Contact [support@ntense.ai](mailto:support@ntense.ai).
