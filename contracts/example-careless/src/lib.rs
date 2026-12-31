//! DELIBERATELY BROKEN. DO NOT COPY.
//!
//! This is the example escrow that fails, written the way many first versions are:
//! `deposit` records what was asked for without checking what arrived, `payout` calls `transfer`
//! in a loop so one bad payee blocks everyone, `refund` writes the money off even when it did not
//! go back, and there is no way to claim later. Shares are worked out in basis points, multiplying
//! before dividing, which overflows on a very large deposit.
#![no_std]
use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, token::TokenClient, Address, Env, Vec,
};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    NotFunded = 3,
    AlreadyFunded = 5,
    NoPayees = 6,
}

#[contracttype]
enum Key {
    Payer,
    Token,
    Held,
}

#[contract]
pub struct CarelessEscrow;

#[contractimpl]
impl CarelessEscrow {
    /// BROKEN: records `amount` without looking at what arrived.
    pub fn deposit(e: Env, token: Address, from: Address, amount: i128) -> Result<i128, Error> {
        from.require_auth();
        if e.storage().instance().has(&Key::Token) {
            return Err(Error::AlreadyFunded);
        }
        TokenClient::new(&e, &token).transfer(&from, e.current_contract_address(), &amount);
        let store = e.storage().instance();
        store.set(&Key::Payer, &from);
        store.set(&Key::Token, &token);
        store.set(&Key::Held, &amount);
        Ok(amount)
    }

    /// BROKEN: one payee who cannot be paid makes the whole payout fail. The last payee gets the
    /// remainder. Always returns 0: nothing is ever saved for later.
    pub fn payout(e: Env, payees: Vec<Address>) -> Result<u32, Error> {
        let store = e.storage().instance();
        let payer: Address = store.get(&Key::Payer).ok_or(Error::NotFunded)?;
        payer.require_auth();
        if payees.is_empty() {
            return Err(Error::NoPayees);
        }
        let token: Address = store.get(&Key::Token).ok_or(Error::NotFunded)?;
        let held: i128 = store.get(&Key::Held).ok_or(Error::NotFunded)?;
        let client = TokenClient::new(&e, &token);
        let me = e.current_contract_address();
        store.set(&Key::Held, &0i128);

        let count = i128::from(payees.len());
        let share_bps = 10_000 / count;
        let mut left = held;
        for (i, payee) in payees.iter().enumerate() {
            let last = i as i128 == count - 1;
            // BROKEN: `held * share_bps` overflows long before `held` itself does.
            let share = if last {
                left
            } else {
                held * share_bps / 10_000
            };
            left -= share;
            client.transfer(&me, &payee, &share);
        }
        Ok(0)
    }

    /// BROKEN: writes the money off without looking at whether it went back.
    pub fn refund(e: Env) -> Result<(), Error> {
        let store = e.storage().instance();
        let payer: Address = store.get(&Key::Payer).ok_or(Error::NotFunded)?;
        payer.require_auth();
        let token: Address = store.get(&Key::Token).ok_or(Error::NotFunded)?;
        let held: i128 = store.get(&Key::Held).ok_or(Error::NotFunded)?;
        store.set(&Key::Held, &0i128);
        let me = e.current_contract_address();
        let _ = TokenClient::new(&e, &token).try_transfer(&me, &payer, &held);
        Ok(())
    }

    pub fn held(e: Env) -> i128 {
        e.storage().instance().get(&Key::Held).unwrap_or(0)
    }
}

#[cfg(test)]
mod test;
