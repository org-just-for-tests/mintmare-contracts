//! Testnet only. Holds the admin role of worthless test assets and lets anyone use it.
#![no_std]
use soroban_sdk::{contract, contractimpl, token::StellarAssetClient, Address, Env};

#[contract]
pub struct Desk;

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
}

#[cfg(test)]
mod test;
