# mintmare-contracts

The contracts for [Mintmare](../../../mintmare): `OddCoin`, `Desk` and two example escrows.
Testnet and local network only.

**Status: Milestone 1.** It holds `probe`, a small test contract for the runner. The other contracts arrive in Milestone 2.
The plan is in `BUILD.md` in the `mintmare` repository.

## Checks

The Rust version is pinned in `rust-toolchain.toml`.

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## Licence

[Apache-2.0](LICENSE)
