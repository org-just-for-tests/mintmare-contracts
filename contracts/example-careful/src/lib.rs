//! The example escrow that passes. Testnet only.
//!
//! `try_transfer` returning OK does not prove money moved, so after every transfer it looks at its
//! own balance. A token that also lies about balances would still fool it, as it would anyone.
#![no_std]
use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, token::TokenClient, Address, Env, Vec,
};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    NothingReceived = 1,
    NothingOwed = 2,
    NotFunded = 3,
    StillBlocked = 4,
    AlreadyFunded = 5,
    NoPayees = 6,
}

#[contracttype]
enum Key {
    Payer,
    Token,
    Held,
    Owed(Address),
}

/// Sends `amount` and says whether it really left. A token can answer OK and move nothing.
fn send(client: &TokenClient, from: &Address, to: &Address, amount: i128) -> bool {
    let before = client.balance(from);
    let answered = matches!(client.try_transfer(from, to, &amount), Ok(Ok(())));
    answered && before - client.balance(from) >= amount
}

#[contract]
pub struct CarefulEscrow;

#[contractimpl]
impl CarefulEscrow {
    /// Records what arrived, not what was promised.
    pub fn deposit(e: Env, token: Address, from: Address, amount: i128) -> Result<i128, Error> {
        from.require_auth();
        if e.storage().instance().has(&Key::Token) {
            return Err(Error::AlreadyFunded);
        }
        let client = TokenClient::new(&e, &token);
        let me = e.current_contract_address();
        let before = client.balance(&me);
        client.transfer(&from, &me, &amount);
        let received = client.balance(&me) - before;
        if received <= 0 {
            return Err(Error::NothingReceived);
        }
        let store = e.storage().instance();
        store.set(&Key::Payer, &from);
        store.set(&Key::Token, &token);
        store.set(&Key::Held, &received);
        Ok(received)
    }

    /// Splits equally. One bad payee never blocks the others. Returns how many shares were saved
    /// for later.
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

        // the issuer may have clawed some back
        let available = held.min(client.balance(&me));
        store.set(&Key::Held, &0i128);

        let count = i128::from(payees.len());
        let mut left = available;
        let mut deferred = 0u32;
        for (i, payee) in payees.iter().enumerate() {
            let last = i as i128 == count - 1;
            let share = if last { left } else { available / count };
            left -= share;
            if !send(&client, &me, &payee, share) {
                let key = Key::Owed(payee);
                let already: i128 = e.storage().persistent().get(&key).unwrap_or(0);
                e.storage().persistent().set(&key, &(already + share));
                deferred += 1;
            }
        }
        Ok(deferred)
    }

    /// Gives the payer back what is held. A payer who cannot be paid now can `claim` it later.
    /// Returns how many refunds were saved for later: 0 or 1.
    pub fn refund(e: Env) -> Result<u32, Error> {
        let store = e.storage().instance();
        let payer: Address = store.get(&Key::Payer).ok_or(Error::NotFunded)?;
        payer.require_auth();
        let token: Address = store.get(&Key::Token).ok_or(Error::NotFunded)?;
        let held: i128 = store.get(&Key::Held).ok_or(Error::NotFunded)?;
        let client = TokenClient::new(&e, &token);
        let me = e.current_contract_address();

        // the issuer may have clawed some back
        let available = held.min(client.balance(&me));
        store.set(&Key::Held, &0i128);

        if !send(&client, &me, &payer, available) {
            let key = Key::Owed(payer);
            let already: i128 = e.storage().persistent().get(&key).unwrap_or(0);
            e.storage().persistent().set(&key, &(already + available));
            return Ok(1);
        }
        Ok(0)
    }

    pub fn claim(e: Env, payee: Address) -> Result<i128, Error> {
        payee.require_auth();
        let key = Key::Owed(payee.clone());
        let owed: i128 = e
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::NothingOwed)?;
        let token: Address = e
            .storage()
            .instance()
            .get(&Key::Token)
            .ok_or(Error::NotFunded)?;
        let me = e.current_contract_address();
        if !send(&TokenClient::new(&e, &token), &me, &payee, owed) {
            return Err(Error::StillBlocked);
        }
        e.storage().persistent().remove(&key);
        Ok(owed)
    }

    pub fn held(e: Env) -> i128 {
        e.storage().instance().get(&Key::Held).unwrap_or(0)
    }
}

#[cfg(test)]
mod test;
