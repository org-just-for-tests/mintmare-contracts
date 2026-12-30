# mintmare-contracts

The contracts for [Mintmare](../../../mintmare): `OddCoin`, `Desk` and two example escrows.
Testnet and local network only.

**Status: Milestone 7.** The contracts are written and tested. The plan is in `BUILD.md` in the
`mintmare` repository.

| Contract | What it is |
|---|---|
| `oddcoin` | A token that misbehaves on request: takes a fee, moves nothing, or crashes |
| `desk` | Holds the admin role of test assets so anyone can mint, freeze and claw back, and switch `TRAP` on and off. Testnet only |
| `example-careless` | An escrow that is **deliberately broken. Do not copy it** |
| `example-careful` | The same escrow done properly, with one gap left on purpose |
| `probe` | A small test contract for the runner: it can also hold tokens and pay them out |
| `shapes` | A test contract with one of each argument type, for the runner |

`escrow-tests` runs both escrows against every bad behaviour.

## Checks

The Rust version is pinned in `rust-toolchain.toml`.

```sh
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
stellar contract build   # needs stellar-cli 30.1.0 or newer
```

## Licence

[Apache-2.0](LICENSE)
