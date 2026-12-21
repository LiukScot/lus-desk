# Development

You need Rust (the version in `rust-toolchain.toml` installs itself) and
Node.js 24.

```bash
cd frontend && npm ci && npm run build && cd ..
mkdir -p data && cp -n examples/desk.json data/
LUS_DESK_DATA=data cargo run
```

Then `npm run dev` in `frontend/` shows page changes at once, on
<http://localhost:5173>.

Checks: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
`cargo test`, and in `frontend/` `npm run check` and `npm test`.
