//! Stands in until OddCoin, Desk and the two example escrows arrive in Milestone 2.
#![no_std]
use soroban_sdk::{contract, contractimpl, Env};

#[contract]
pub struct Placeholder;

#[contractimpl]
impl Placeholder {
    pub fn ping(_e: Env) -> u32 {
        1
    }
}

#[cfg(test)]
mod test;
