# Russ.MD

A native macOS app for writing and reading markdown notes kept as plain `.md` files in a folder you choose. It is written in Rust on [GPUI](https://gpui.rs/) with the [GPUI Kit](https://gpui-kit.com) component library.

The app is at an early stage: the workspace builds and opens a blank window, and nothing else works yet. What it is going to do, and in what order, is in the [development plan](docs/development/plan.md). How it will look is in the [design document](docs/development/design.md).

## Building

You need macOS 15 or later, the Xcode Command Line Tools and Rust 1.100 or later. Full Xcode is not needed.

```bash
cargo run -p russmd-app
```

```bash
cargo test
```

```bash
cargo clippy --all-targets
```

## Layout

```
russ-md/
├── crates/
│   ├── core/    everything that is not UI; no GPUI dependency
│   ├── app/     the GPUI window (binary: russmd)
│   └── mcp/     the MCP server for AI assistants (binary: russmd-mcp, a placeholder for now)
├── spikes/      throwaway experiments from milestone 0, in their own Cargo workspace
└── docs/development/
```

Working rules for contributors and coding agents are in [AGENTS.md](AGENTS.md).

## Licence

MIT. See [LICENSE](LICENSE).
