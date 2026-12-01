# AGENTS.md

## Development

- Work on a feature branch and open a pull request. Never push directly to `main`.
- Leave merges and PR approvals to the maintainer unless they explicitly authorize the specific action.
- Sign off every commit with `git commit -s` and explain why the change is needed.
- Keep the README and changelog current when user-facing behavior changes. Add targeted regression tests for fixes and verify desktop interactions when they change.
- Run `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, and `cargo test --locked` before handing off a PR. Report the platforms and flows actually tested.
- Keep app discovery and installation separate from the launcher UI. Keep downloads and extraction off the UI thread. Verify the official release digest and stage managed installs before making them active. Preserve a working install if an update fails.
- Preserve user files and preferences. Keep the app free of telemetry, and contact only the supported apps' official GitHub repositories and their release download endpoints for managed installs. Use dependencies and assets with compatible licenses.

## Releases

1. Prepare releases on a branch. Update the version in `Cargo.toml` and `Cargo.lock`, the changelog and README, the Flatpak release entry, and the notes in `docs/releases/v<version>.md`.
2. Rehearse the Windows installer and portable ZIP, Linux tarball and Flatpak, and universal macOS DMG. The PR packaging run stages the downloads with `SHA256SUMS.txt`. The **Release packages** workflow can also be dispatched manually.
3. Open a release PR and verify its checks. Give the maintainer the PR, package run, and intended tag.
4. The maintainer merges the PR, creates the matching `v<version>` tag from the release commit on `main`, and publishes the GitHub release. Get explicit authorization before performing any of those actions for the maintainer.
5. The published release triggers the workflow to check the tag, build the packages, and attach them with the checksum file. If the release description is empty, the workflow copies the notes from the tagged commit. Verify the published assets after the maintainer releases. Leave existing tags and published releases to the maintainer.

When scaffolding another Oxy repository, add its own `AGENTS.md` with these branch, sign-off, verification, and maintainer release rules before the first release. Adapt the project-specific commands and package list to that repo.
