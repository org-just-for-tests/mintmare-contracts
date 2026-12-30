//! The last row: a token that calls back into the escrow is stopped by the network itself.
use example_careful::{CarefulEscrow, CarefulEscrowClient};
use example_careless::{CarelessEscrow, CarelessEscrowClient};
use soroban_sdk::{
    contract, contractimpl, symbol_short, testutils::Address as _, Address, Env, Symbol, Val, Vec,
};

const TARGET: Symbol = symbol_short!("target");

/// A token whose `transfer` calls `held` on the contract that is paying.
#[contract]
struct CallsBack;

#[contractimpl]
impl CallsBack {
    pub fn aim(e: Env, target: Address) {
        e.storage().instance().set(&TARGET, &target);
    }
    pub fn balance(_e: Env, _id: Address) -> i128 {
        0
    }
    pub fn transfer(e: Env, _from: Address, _to: Address, _amount: i128) {
        let target: Address = e.storage().instance().get(&TARGET).unwrap();
        let _: Val = e.invoke_contract(&target, &symbol_short!("held"), Vec::new(&e));
    }
}

#[test]
fn a_token_cannot_call_back_into_the_contract() {
    let e = Env::default();
    e.mock_all_auths();
    let token = CallsBackClient::new(&e, &e.register(CallsBack, ()));
    let payer = Address::generate(&e);

    let first = CarelessEscrowClient::new(&e, &e.register(CarelessEscrow, ()));
    token.aim(&first.address);
    assert!(first.try_deposit(&token.address, &payer, &1000).is_err());
    assert_eq!(first.held(), 0);

    let second = CarefulEscrowClient::new(&e, &e.register(CarefulEscrow, ()));
    token.aim(&second.address);
    assert!(second.try_deposit(&token.address, &payer, &1000).is_err());
    assert_eq!(second.held(), 0);

    // Calling a different contract is fine, so it is the re-entry that was refused.
    token.aim(&second.address);
    assert!(first.try_deposit(&token.address, &payer, &1000).is_ok());
}
