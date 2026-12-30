use super::{Placeholder, PlaceholderClient};
use soroban_sdk::Env;

#[test]
fn the_toolchain_builds_and_runs_a_contract() {
    let e = Env::default();
    let id = e.register(Placeholder, ());
    assert_eq!(PlaceholderClient::new(&e, &id).ping(), 1);
}
