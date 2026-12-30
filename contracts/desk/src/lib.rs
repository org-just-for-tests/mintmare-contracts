//! Testnet only. Holds the admin role of worthless test tokens and lets anyone use it.
#![no_std]
use soroban_sdk::{
    contract, contractclient, contracterror, contractimpl, contracttype, panic_with_error,
    token::{StellarAssetClient, TokenClient},
    Address, Env, String,
};

/// The same shape as OddCoin's.
#[contracttype]
pub enum Behaviour {
    Normal,
    Fee(u32),
    Noop,
    Trap,
}

#[contractclient(name = "SwitchClient")]
pub trait Switch {
    fn set_behaviour(e: Env, behaviour: Behaviour);
}

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    NotTheTrapToken = 1,
}

#[contract]
pub struct Desk;

/// Only the token called TRAP can be switched, so nobody can turn FEE or NOOP into a good token.
fn switch(e: &Env, token: &Address, behaviour: Behaviour) {
    if TokenClient::new(e, token).symbol() != String::from_str(e, "TRAP") {
        panic_with_error!(e, Error::NotTheTrapToken);
    }
    SwitchClient::new(e, token).set_behaviour(&behaviour);
}

#[contractimpl]
impl Desk {
    pub fn drip(e: Env, asset: Address, to: Address, amount: i128) {
        StellarAssetClient::new(&e, &asset).mint(&to, &amount);
    }

    pub fn freeze(e: Env, asset: Address, who: Address) {
        StellarAssetClient::new(&e, &asset).set_authorized(&who, &false);
    }

    pub fn thaw(e: Env, asset: Address, who: Address) {
        StellarAssetClient::new(&e, &asset).set_authorized(&who, &true);
    }

    pub fn claw(e: Env, asset: Address, from: Address, amount: i128) {
        StellarAssetClient::new(&e, &asset).clawback(&from, &amount);
    }

    /// TRAP starts crashing on every transfer.
    pub fn trap(e: Env, asset: Address) {
        switch(&e, &asset, Behaviour::Trap);
    }

    /// TRAP works again.
    pub fn calm(e: Env, asset: Address) {
        switch(&e, &asset, Behaviour::Normal);
    }
}

#[cfg(test)]
mod test;
