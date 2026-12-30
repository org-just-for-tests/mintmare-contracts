//! A token that misbehaves on request. Testnet only: it is worthless and deliberately broken.
//!
//! It is bad in exactly one way at a time. In every other way it is meant to be a normal token.
#![no_std]
use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, token::TokenInterface,
    Address, Env, MuxedAddress, String,
};
use soroban_token_sdk::events::{
    Approve, Burn, MintWithAmountOnly, Transfer, TransferWithAmountOnly,
};

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Behaviour {
    Normal,
    /// Keeps this many basis points of every transfer.
    Fee(u32),
    /// Returns success and moves nothing.
    Noop,
    /// Crashes on every transfer.
    Trap,
}

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    NegativeAmount = 1,
    InsufficientBalance = 2,
    InsufficientAllowance = 3,
    Trapped = 4,
    BadFee = 5,
    BadExpiry = 6,
}

#[contracttype]
#[derive(Clone)]
enum Key {
    Admin,
    Decimals,
    Symbol,
    Behaviour,
    Balance(Address),
    Allowance(Address, Address),
}

#[contracttype]
#[derive(Clone)]
struct Allowance {
    amount: i128,
    live_until: u32,
}

/// About one day of ledgers.
const DAY: u32 = 17_280;
/// Balances and the settings are kept alive this long after they were last written.
const KEEP_FOR: u32 = 30 * DAY;
const EXTEND_BELOW: u32 = KEEP_FOR - DAY;

#[contract]
pub struct OddCoin;

fn keep_settings(e: &Env) {
    e.storage().instance().extend_ttl(EXTEND_BELOW, KEEP_FOR);
}

fn balance_of(e: &Env, who: &Address) -> i128 {
    e.storage()
        .persistent()
        .get(&Key::Balance(who.clone()))
        .unwrap_or(0)
}

fn set_balance(e: &Env, who: &Address, amount: i128) {
    let key = Key::Balance(who.clone());
    e.storage().persistent().set(&key, &amount);
    e.storage()
        .persistent()
        .extend_ttl(&key, EXTEND_BELOW, KEEP_FOR);
}

fn check_amount(e: &Env, amount: i128) {
    if amount < 0 {
        panic_with_error!(e, Error::NegativeAmount);
    }
}

fn debit(e: &Env, who: &Address, amount: i128) {
    check_amount(e, amount);
    let balance = balance_of(e, who);
    if balance < amount {
        panic_with_error!(e, Error::InsufficientBalance);
    }
    set_balance(e, who, balance - amount);
}

/// The one place where the behaviour matters. The events say what really happened to the balances.
fn move_tokens(e: &Env, from: &Address, to: &Address, to_muxed_id: Option<u64>, amount: i128) {
    let behaviour: Behaviour = e.storage().instance().get(&Key::Behaviour).unwrap();
    let fee = match behaviour {
        Behaviour::Normal => 0,
        Behaviour::Fee(bps) => amount * i128::from(bps) / 10_000,
        Behaviour::Noop => return,
        Behaviour::Trap => panic_with_error!(e, Error::Trapped),
    };
    keep_settings(e);
    debit(e, from, amount);
    let arrived = amount - fee;
    set_balance(e, to, balance_of(e, to) + arrived);

    let (from, to) = (from.clone(), to.clone());
    if to_muxed_id.is_none() {
        TransferWithAmountOnly {
            from: from.clone(),
            to,
            amount: arrived,
        }
        .publish(e);
    } else {
        Transfer {
            from: from.clone(),
            to,
            to_muxed_id,
            amount: arrived,
        }
        .publish(e);
    }
    if fee > 0 {
        Burn { from, amount: fee }.publish(e);
    }
}

fn read_allowance(e: &Env, from: &Address, spender: &Address) -> Allowance {
    let none = Allowance {
        amount: 0,
        live_until: 0,
    };
    let key = Key::Allowance(from.clone(), spender.clone());
    let found: Allowance = e.storage().temporary().get(&key).unwrap_or(none.clone());
    if found.live_until < e.ledger().sequence() {
        none
    } else {
        found
    }
}

fn spend_allowance(e: &Env, from: &Address, spender: &Address, amount: i128) {
    check_amount(e, amount);
    let mut allowance = read_allowance(e, from, spender);
    if allowance.amount < amount {
        panic_with_error!(e, Error::InsufficientAllowance);
    }
    if amount > 0 {
        allowance.amount -= amount;
        e.storage()
            .temporary()
            .set(&Key::Allowance(from.clone(), spender.clone()), &allowance);
    }
}

fn check_behaviour(e: &Env, behaviour: Behaviour) {
    if let Behaviour::Fee(bps) = behaviour {
        if bps > 10_000 {
            panic_with_error!(e, Error::BadFee);
        }
    }
}

#[contractimpl]
impl OddCoin {
    pub fn __constructor(
        e: Env,
        admin: Address,
        symbol: String,
        decimals: u32,
        behaviour: Behaviour,
    ) {
        check_behaviour(&e, behaviour);
        let store = e.storage().instance();
        store.set(&Key::Admin, &admin);
        store.set(&Key::Symbol, &symbol);
        store.set(&Key::Decimals, &decimals);
        store.set(&Key::Behaviour, &behaviour);
        keep_settings(&e);
    }

    pub fn mint(e: Env, to: Address, amount: i128) {
        Self::admin(e.clone()).require_auth();
        check_amount(&e, amount);
        keep_settings(&e);
        set_balance(&e, &to, balance_of(&e, &to) + amount);
        MintWithAmountOnly { to, amount }.publish(&e);
    }

    pub fn set_behaviour(e: Env, behaviour: Behaviour) {
        Self::admin(e.clone()).require_auth();
        check_behaviour(&e, behaviour);
        keep_settings(&e);
        e.storage().instance().set(&Key::Behaviour, &behaviour);
    }

    pub fn admin(e: Env) -> Address {
        e.storage().instance().get(&Key::Admin).unwrap()
    }
}

#[contractimpl(contracttrait)]
impl TokenInterface for OddCoin {
    fn allowance(e: Env, from: Address, spender: Address) -> i128 {
        read_allowance(&e, &from, &spender).amount
    }

    fn approve(e: Env, from: Address, spender: Address, amount: i128, live_until_ledger: u32) {
        from.require_auth();
        check_amount(&e, amount);
        let now = e.ledger().sequence();
        if amount > 0 && live_until_ledger < now {
            panic_with_error!(&e, Error::BadExpiry);
        }
        keep_settings(&e);
        let key = Key::Allowance(from.clone(), spender.clone());
        let value = Allowance {
            amount,
            live_until: live_until_ledger,
        };
        e.storage().temporary().set(&key, &value);
        if amount > 0 {
            let lasts = live_until_ledger - now;
            e.storage().temporary().extend_ttl(&key, lasts, lasts);
        }
        Approve {
            from,
            spender,
            amount,
            live_until_ledger,
        }
        .publish(&e);
    }

    fn balance(e: Env, id: Address) -> i128 {
        balance_of(&e, &id)
    }

    fn transfer(e: Env, from: Address, to: MuxedAddress, amount: i128) {
        from.require_auth();
        check_amount(&e, amount);
        move_tokens(&e, &from, &to.address(), to.id(), amount);
    }

    fn transfer_from(e: Env, spender: Address, from: Address, to: Address, amount: i128) {
        spender.require_auth();
        spend_allowance(&e, &from, &spender, amount);
        move_tokens(&e, &from, &to, None, amount);
    }

    fn burn(e: Env, from: Address, amount: i128) {
        from.require_auth();
        keep_settings(&e);
        debit(&e, &from, amount);
        Burn { from, amount }.publish(&e);
    }

    fn burn_from(e: Env, spender: Address, from: Address, amount: i128) {
        spender.require_auth();
        spend_allowance(&e, &from, &spender, amount);
        keep_settings(&e);
        debit(&e, &from, amount);
        Burn { from, amount }.publish(&e);
    }

    fn decimals(e: Env) -> u32 {
        e.storage().instance().get(&Key::Decimals).unwrap()
    }

    fn name(e: Env) -> String {
        String::from_str(&e, "Mintmare test token")
    }

    fn symbol(e: Env) -> String {
        e.storage().instance().get(&Key::Symbol).unwrap()
    }
}

#[cfg(test)]
mod test;
