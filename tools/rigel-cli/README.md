# rigel CLI

Command-line access to the RigelOS building blocks. Useful for packagers,
support and debugging before the graphical tools exist.

```sh
cargo run -p rigel-cli -- hwdb validate hardware/compatibility/rigel-hwdb.toml
cargo run -p rigel-cli -- hwdb match hardware/compatibility/rigel-hwdb.toml pci:1002:73bf
cargo run -p rigel-cli -- pkg build applications/files --key <64 hex> --epoch 0
cargo run -p rigel-cli -- pkg inspect build/files.rpk --list
```

## Commands

| Command | Purpose |
| --- | --- |
| `pkg build <dir>` | Build a `.rpk` from a directory containing `rigel.toml`, optionally signed |
| `pkg inspect <file.rpk>` | Verify integrity, and verify the signature when `--key` is given |
| `hwdb validate <file>` | Validate a hardware database against the schema rules |
| `hwdb match <file> <id>` | Resolve a hardware ID to candidates, ranked |
| `hwdb show <file>` | List every driver and device record |

## Exit codes

0 success, 1 the input was invalid or verification failed, 2 the command line was
wrong. Scripts can rely on these distinctions: a signature failure is not a usage
error.

## Notes

`pkg inspect` prints `signature present, not verified` when no key is supplied.
That wording is deliberate: reading a signature is not verifying it, and a tool
that blurred the two would train users to trust an unchecked package.

`pkg build` refuses a manifest whose declared entrypoint is absent from the
directory, so a package that cannot launch fails at build time rather than at
first run.
