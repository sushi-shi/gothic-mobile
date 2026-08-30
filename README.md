# Gothic 3: The Beginning — J2ME recovery & native Rust port

A game-preservation project: recover handy-games' 2008 J2ME game *Gothic 3: The
Beginning* from its surviving builds and reimplement it as a maintainable native
Rust game for Linux and the browser.

Two implementations, in order:

1. a **strict Rust transliteration** of the recovered Java — provably the same
   program, the executable specification; then
2. an **idiomatic modern Rust game**, validated frame-for-frame against (1).

This repository is **resource-free** and dedicated to the public domain (CC0): it
contains only recovered-by-hand reconstruction and our own code. The original
game binaries are never committed; they live in a private `gothic-resources`
repository and are materialized locally by an explicit fetch. Those original
works remain the property of their respective rights holders and are **not**
covered by the CC0 dedication.

## Getting started

```sh
nix develop
just bootstrap ../gothic-resources   # or a git URL, or $GOTHIC_RESOURCES
just check
```

See `docs/` for the format, transliteration, gate, and status documents, and
`~/.claude/plans/harmonic-finding-matsumoto.md` for the full plan and the
14-rule preventive rulebook distilled from the sibling `stalker-mobile` port.

## Status

Early. See `docs/STATUS.md`.
