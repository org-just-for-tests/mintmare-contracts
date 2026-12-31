# mintmare-contracts

The contracts for [Mintmare](../../../mintmare): `OddCoin`, `Desk` and two example escrows.
Testnet and local network only.

**Version 0.1.0.** The plan is in `BUILD.md` in the `mintmare` repository.

| Contract | What it is |
|---|---|
| `oddcoin` | A token that misbehaves on request: takes a fee, moves nothing, or crashes |
| `desk` | Holds the admin role of test assets so anyone can mint, freeze and claw back, and switch `TRAP` on and off. Testnet only |
| `example-careless` | An escrow that is **deliberately broken. Do not copy it** |
| `example-careful` | The same escrow done properly, with one gap left on purpose |
| `probe` | A small test contract for the runner: it can also hold tokens and pay them out |
| `shapes` | A test contract with one of each argument type, for the runner |

`escrow-tests` runs both escrows against every bad behaviour.

## A short example

See what each bad token does to a broken escrow and to a careful one, in the simulated ledger:

```sh
git clone https://github.com/org-just-for-tests/mintmare-contracts
cd mintmare-contracts
cargo test -p escrow-tests
```

Thirteen tests pass. The expected results for both escrows are in
[table.rs](contracts/escrow-tests/src/table.rs). The first run compiles the Soroban SDK, which takes a few minutes.

## Checks

The Rust version is pinned in `rust-toolchain.toml`.

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
stellar contract build   # needs stellar-cli 30.1.0 or newer
```

## Licence

[Apache-2.0](LICENSE)
