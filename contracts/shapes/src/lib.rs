//! A test contract for how the runner reads argument types: one of each kind.
//! It is not one of the examples and does nothing useful.
#![no_std]
use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, Address, Bytes, BytesN, Env, Map, String,
    Symbol, Vec,
};

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    NotSet = 1,
}

/// An enum, with and without values.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Colour {
    Red,
    Mix(u32, u32),
}

/// An enum that is only a number.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Level {
    Low = 1,
    High = 2,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Share {
    pub winner: Address,
    pub share_bps: u32,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Everything {
    pub who: Address,
    pub big: i128,
    pub huge: u128,
    pub time: u64,
    pub offset: i64,
    pub count: u32,
    pub change: i32,
    pub yes: bool,
    pub text: String,
    pub word: Symbol,
    pub hash: BytesN<32>,
    pub data: Bytes,
    pub shares: Vec<Share>,
    pub maybe: Option<Address>,
    pub colour: Colour,
    pub level: Level,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Summary {
    pub owner: Address,
    pub held: i128,
}

#[contract]
pub struct Shapes;

#[contractimpl]
impl Shapes {
    pub fn __constructor(e: Env, owner: Address, note: Option<Symbol>) {
        e.storage()
            .instance()
            .set(&Symbol::new(&e, "owner"), &owner);
        let _ = note;
    }

    pub fn echo(_e: Env, all: Everything) -> Everything {
        all
    }

    pub fn pair(_e: Env, amount: i128, at: Option<u64>) -> (i128, Option<u64>) {
        (amount, at)
    }

    pub fn summary(e: Env) -> Result<Summary, Error> {
        let key = Symbol::new(&e, "owner");
        let owner = e.storage().instance().get(&key).ok_or(Error::NotSet)?;
        Ok(Summary { owner, held: 7 })
    }

    /// A map is a type the runner does not support yet.
    pub fn tally(_e: Env, votes: Map<Symbol, u32>) -> u32 {
        votes.len()
    }
}

#[cfg(test)]
mod test;
