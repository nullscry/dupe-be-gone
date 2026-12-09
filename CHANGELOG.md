# Changelog

## Unreleased

### Changed

- Relicensed from GPL-3.0 to MIT OR Apache-2.0.
- Updated to Rust edition 2024, sha2 0.11 and current clap and rayon.

## 0.1.0

### Fixed

- Symlinks are no longer followed. Before, a link and its target were offered
  as duplicates, so keeping the link deleted the real file, and a symlink loop
  recursed forever.
- In the default (per-directory) mode, different files in different
  directories could be reported as duplicates. Only file contents are hashed
  now.
- Closing the input at the prompt no longer loops forever; it exits without
  deleting anything.
- An unreadable file or directory is reported and skipped instead of ending
  the run.
- `--version` printed a hardcoded version, and the help text was misleading.

### Changed

- `DIR` is now a required argument.
- Prebuilt binaries for x86_64 and aarch64 Linux and macOS, and x86_64 Windows.

## 0.0.1 and 0.0.2

Early releases.
