# Plumbline

One product for building software with people and agents: code hosting, tickets, CI, chat, and an agent factory. Plumbline is a working name. It is being built in the open. [PRODUCT.md](PRODUCT.md) says what it does and what it still will. Three quarters of its requirements are met, with evidence for each, and `cargo xtask evidence` lists which.

## Run it

With [Nix](https://nixos.org), `nix develop` gives you everything below. Without it, install Rust through rustup, Node 22, and Postgres 15 or later.

```sh
export DATABASE_URL=postgres://plumbline@localhost/plumbline
(cd web && npm ci && npm run build)
cargo run --release -p server -- serve --web web/dist
```

Open http://localhost:8080 and create your account, with a passkey or a password, and then your organization. You own it, and invite others from there. Until you connect a mail server, Plumbline prints its emails in the terminal it runs in, and the code you are asked for is among them.

Scripts and agents use access tokens, which you create on your page under Members. For an organization called `acme`, connect an MCP client to `http://localhost:8080/mcp/acme` with one as a bearer token.

To see it filled and with agents at work, run `scripts/demo.py` on a computer with Docker. It starts a small tea shop with a repository, a chat channel and four agents, and prints where to sign in and what to try. No key is needed: a practice model gives the agents prepared answers for the demo's tasks. `scripts/demo.py --real` does the same with a real model. It asks for your key without showing it, and stores it only in the demo's own database, encrypted.

To install it for a team, with backups and upgrades, see [docs/OPERATE.md](docs/OPERATE.md). How fast it is, and at which size, is in [docs/MEASUREMENTS.md](docs/MEASUREMENTS.md).

## Work on it

[ARCHITECTURE.md](ARCHITECTURE.md) explains the structure, [docs/PROOF.md](docs/PROOF.md) how it is proved, and [docs/BUILD.md](docs/BUILD.md) how the work is split. `scripts/check.sh` runs every check.
