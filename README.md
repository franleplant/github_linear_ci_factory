# Plumbline

One product for building software with people and agents: code hosting, tickets, CI, chat, and an agent factory. Plumbline is a working name. It is being built in the open. [PRODUCT.md](PRODUCT.md) says what it will do, and most of that is not here yet: `cargo xtask evidence` lists what is.

## Run it

With [Nix](https://nixos.org), `nix develop` gives you everything below. Without it, install Rust through rustup, Node 22, and Postgres 15 or later.

```sh
export DATABASE_URL=postgres://plumbline@localhost/plumbline
(cd web && npm ci && npm run build)
cargo run --release -p server -- init --org acme --owner "Your name"   # prints your access token
cargo run --release -p server -- serve --web web/dist
```

Open http://127.0.0.1:8080 and sign in with the organization `acme` and the token. Connect an MCP client to `http://127.0.0.1:8080/mcp/acme` with the same token as a bearer token.

To install it for a team, with backups and upgrades, see [docs/OPERATE.md](docs/OPERATE.md).

## Work on it

[ARCHITECTURE.md](ARCHITECTURE.md) explains the structure, [docs/PROOF.md](docs/PROOF.md) how it is proved, and [docs/BUILD.md](docs/BUILD.md) how the work is split. `scripts/check.sh` runs every check.
