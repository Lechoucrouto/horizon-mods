# horizon-mods

Each folder in `mods/` is one native mod: `mod.json` (name, description),
`horizon-mixin.toml` and its `.rs` files (see
https://github.com/horizon-rust/horizon-mixins). Pushing to `main` builds them.

A native mod can do anything on the site, including to players' worlds. Read
every pull request, its Rust and its TOML, before merging it.
