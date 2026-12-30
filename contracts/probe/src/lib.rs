//! A test contract for the runner: each way a `call` can end, and a plain holder of tokens for the
//! asset self-test. Anyone can empty it.
//! It is not one of the examples and nobody should copy it.
#![no_std]
use soroban_sdk::{contract, contracterror, contractimpl, token::TokenClient, Address, Env};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    /// The probe refused, as asked.
    Refused = 1,
    /// Has the same number as the asset contract's "balance is not authorised", on purpose.
    SameNumberAsTheTokens = 11,
}

#[contract]
pub struct Probe;

#[contractimpl]
impl Probe {
    /// Returns `amount`, or an error this contract declares when `refuse` is true.
    pub fn check(_e: Env, amount: i128, refuse: bool) -> Result<i128, Error> {
        if refuse {
            return Err(Error::Refused);
        }
        Ok(amount)
    }

    /// Moves tokens from `from`. Any failure here is the token's, not the probe's.
    pub fn pass_on(
        e: Env,
        token: Address,
        from: Address,
        to: Address,
        amount: i128,
    ) -> Result<i128, Error> {
        from.require_auth();
        TokenClient::new(&e, &token).transfer(&from, &to, &amount);
        Ok(amount)
    }

    /// Pays out of what the probe itself holds.
    pub fn give(e: Env, token: Address, to: Address, amount: i128) {
        TokenClient::new(&e, &token).transfer(&e.current_contract_address(), &to, &amount);
    }
}

#[cfg(test)]
mod test;
