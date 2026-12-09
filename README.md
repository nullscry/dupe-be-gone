# dupe-be-gone

[![Build Status](https://github.com/nullscry/dupe-be-gone/actions/workflows/ci.yml/badge.svg)](https://github.com/nullscry/dupe-be-gone/actions/workflows/ci.yml)
[![Release Status](https://github.com/nullscry/dupe-be-gone/actions/workflows/release.yml/badge.svg)](https://github.com/nullscry/dupe-be-gone/releases)
[![Crate Status](https://img.shields.io/crates/v/dupe-be-gone.svg)](https://crates.io/crates/dupe-be-gone)

A multi-threaded duplicate file cleaner usable as a CLI application.

## Target Platforms

- aarch64-linux
- x86_64-linux
- x86_64-macos
- aarch64-macos (Apple Silicon)
- x86_64-windows

## Installation

- Using cargo

  - ```sh
    cargo install dupe-be-gone
    ```

    will report where the binary is installed. Like in Linux:

    ```sh
    Installing /home/<youruser>/.cargo/bin/dupe-be-gone
    ```

  - Then invoke the binary with

    ```sh
    /home/<youruser>/.cargo/bin/dupe-be-gone
    ```

    OR if `/home/<youruser>/.cargo/bin/` is in your PATH

    ```sh
    dupe-be-gone
    ```

- Using precompiled binaries

  - Download and install latest version for your architecture from [releases](https://github.com/nullscry/dupe-be-gone/releases)
  - Unzip, untar and directly use the binary like:
    ```sh
    dupe-be-gone
    ```
  - You might need to give executable permissions to the binary like:
    ```sh
    chmod +x dupe-be-gone
    ```

## Usage

```sh
dupe-be-gone --help
A multi-threaded duplicate file cleaner usable as a CLI application.

Usage: dupe-be-gone [OPTIONS] <DIR>

Arguments:
  <DIR>  Directory to search recursively for duplicate files

Options:
  -c, --combined           Also treat files in different directories as duplicates of each other. By default, only files within the same directory are compared
  -s, --silent             Don't print progress messages
  -t, --threads <THREADS>  Number of threads to use for hashing. Higher values can speed up the search, but also use more resources [default: 128]
  -h, --help               Print help
  -V, --version            Print version
```

### How it works

- Files are compared by the SHA-256 hash of their contents, hashed in parallel.
- By default, only files in the same directory count as duplicates of each
  other. Use `--combined` to compare across the whole tree.
- For each group of duplicates you pick one file to keep, or `0` to keep them
  all. Nothing is deleted until every group has been answered; if input ends
  early, the tool exits without deleting anything.
- Symlinks and special files are never followed or deleted, and files that
  can't be read are reported and skipped.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.
