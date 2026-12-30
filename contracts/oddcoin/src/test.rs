extern crate std;

use super::{Behaviour, Error, Key, OddCoin, OddCoinArgs, OddCoinClient, KEEP_FOR};
use soroban_sdk::{
    testutils::{
        storage::Persistent as _, Address as _, Events as _, Ledger as _, MuxedAddress as _,
    },
    Address, Env, Event as _, MuxedAddress, String,
};
use soroban_token_sdk::events::{
    Approve, Burn, MintWithAmountOnly, Transfer, TransferWithAmountOnly,
};

struct Setup {
    e: Env,
    coin: OddCoinClient<'static>,
    id: Address,
    alice: Address,
    bob: Address,
    spender: Address,
}

fn setup(behaviour: Behaviour) -> Setup {
    let e = Env::default();
    e.mock_all_auths();
    let (admin, alice, bob, spender) = (
        Address::generate(&e),
        Address::generate(&e),
        Address::generate(&e),
        Address::generate(&e),
    );
    let symbol = String::from_str(&e, "ODD");
    let id = e.register(
        OddCoin,
        OddCoinArgs::__constructor(&admin, &symbol, &7, &behaviour),
    );
    let coin = OddCoinClient::new(&e, &id);
    coin.mint(&alice, &1000);
    Setup {
        e,
        coin,
        id,
        alice,
        bob,
        spender,
    }
}

impl Setup {
    fn balances(&self) -> (i128, i128) {
        (self.coin.balance(&self.alice), self.coin.balance(&self.bob))
    }
    fn allow(&self, amount: i128) {
        self.coin.approve(
            &self.alice,
            &self.spender,
            &amount,
            &(self.e.ledger().sequence() + 100),
        );
    }
}

#[test]
fn a_normal_coin_moves_tokens_both_ways() {
    let s = setup(Behaviour::Normal);
    s.coin.transfer(&s.alice, &s.bob, &100);
    assert_eq!(s.balances(), (900, 100));
    s.allow(50);
    s.coin.transfer_from(&s.spender, &s.alice, &s.bob, &50);
    assert_eq!(s.balances(), (850, 150));
    assert_eq!(s.coin.allowance(&s.alice, &s.spender), 0);
}

#[test]
fn a_fee_coin_keeps_its_share_on_both_transfer_functions() {
    let s = setup(Behaviour::Fee(100));
    s.coin.transfer(&s.alice, &s.bob, &500);
    assert_eq!(s.balances(), (500, 495));
    s.allow(200);
    s.coin.transfer_from(&s.spender, &s.alice, &s.bob, &200);
    assert_eq!(s.balances(), (300, 693));
}

#[test]
fn a_noop_coin_says_ok_and_moves_nothing() {
    let s = setup(Behaviour::Noop);
    s.coin.transfer(&s.alice, &s.bob, &100);
    assert_eq!(s.e.events().all().events().len(), 0);
    s.allow(50);
    s.coin.transfer_from(&s.spender, &s.alice, &s.bob, &50);
    assert_eq!(s.balances(), (1000, 0));
}

#[test]
fn a_trap_coin_crashes_on_both_transfer_functions_until_switched_back() {
    let s = setup(Behaviour::Normal);
    s.allow(50);
    s.coin.set_behaviour(&Behaviour::Trap);
    let trapped = soroban_sdk::Error::from_contract_error(Error::Trapped as u32);
    let direct = s.coin.try_transfer(&s.alice, &s.bob, &100);
    assert_eq!(direct.unwrap_err().unwrap(), trapped);
    let spent = s.coin.try_transfer_from(&s.spender, &s.alice, &s.bob, &50);
    assert_eq!(spent.unwrap_err().unwrap(), trapped);
    assert_eq!(s.balances(), (1000, 0));
    assert_eq!(s.coin.allowance(&s.alice, &s.spender), 50);

    s.coin.set_behaviour(&Behaviour::Normal);
    s.coin.transfer(&s.alice, &s.bob, &100);
    assert_eq!(s.balances(), (900, 100));
}

#[test]
fn an_allowance_expires_and_cannot_start_in_the_past() {
    let s = setup(Behaviour::Normal);
    s.e.ledger().set_sequence_number(10);
    s.coin.approve(&s.alice, &s.spender, &50, &20);
    s.e.ledger().set_sequence_number(20);
    assert_eq!(s.coin.allowance(&s.alice, &s.spender), 50);
    s.e.ledger().set_sequence_number(21);
    assert_eq!(s.coin.allowance(&s.alice, &s.spender), 0);
    assert!(s
        .coin
        .try_transfer_from(&s.spender, &s.alice, &s.bob, &1)
        .is_err());
    assert!(s.coin.try_approve(&s.alice, &s.spender, &50, &20).is_err());
    // Taking an allowance away is allowed with any date.
    s.coin.approve(&s.alice, &s.spender, &0, &0);
}

#[test]
fn a_spender_cannot_take_more_than_allowed() {
    let s = setup(Behaviour::Normal);
    s.allow(50);
    assert!(s
        .coin
        .try_transfer_from(&s.spender, &s.alice, &s.bob, &51)
        .is_err());
    assert!(s.coin.try_burn_from(&s.spender, &s.alice, &51).is_err());
    s.coin.burn_from(&s.spender, &s.alice, &30);
    assert_eq!(s.coin.allowance(&s.alice, &s.spender), 20);
    assert_eq!(s.balances(), (970, 0));
}

#[test]
fn zero_is_allowed_and_negative_amounts_are_not() {
    let s = setup(Behaviour::Normal);
    s.coin.transfer(&s.alice, &s.bob, &0);
    s.coin.mint(&s.bob, &0);
    s.coin.burn(&s.alice, &0);
    s.coin.transfer_from(&s.spender, &s.alice, &s.bob, &0);
    assert!(s.coin.try_transfer(&s.alice, &s.bob, &-1).is_err());
    assert!(s
        .coin
        .try_transfer_from(&s.spender, &s.alice, &s.bob, &-1)
        .is_err());
    assert!(s.coin.try_approve(&s.alice, &s.spender, &-1, &100).is_err());
    assert!(s.coin.try_mint(&s.bob, &-1).is_err());
    assert!(s.coin.try_burn(&s.alice, &-1).is_err());
    assert!(s.coin.try_burn_from(&s.spender, &s.alice, &-1).is_err());
    assert_eq!(s.balances(), (1000, 0));
}

#[test]
fn nobody_can_spend_more_than_they_hold() {
    let s = setup(Behaviour::Normal);
    assert!(s.coin.try_transfer(&s.alice, &s.bob, &1001).is_err());
    assert!(s.coin.try_burn(&s.alice, &1001).is_err());
    assert_eq!(s.balances(), (1000, 0));
}

#[test]
fn only_the_admin_can_mint_or_change_the_behaviour() {
    let s = setup(Behaviour::Normal);
    s.e.set_auths(&[]);
    assert!(s.coin.try_mint(&s.bob, &1).is_err());
    assert!(s.coin.try_set_behaviour(&Behaviour::Trap).is_err());
    assert!(s.coin.try_transfer(&s.alice, &s.bob, &1).is_err());
    assert_eq!(s.balances(), (1000, 0));
}

#[test]
fn a_fee_over_the_whole_amount_is_refused() {
    let s = setup(Behaviour::Normal);
    assert!(s.coin.try_set_behaviour(&Behaviour::Fee(10_001)).is_err());
    s.coin.set_behaviour(&Behaviour::Fee(10_000));
    s.coin.transfer(&s.alice, &s.bob, &100);
    assert_eq!(s.balances(), (900, 0));
}

#[test]
fn events_say_what_happened_to_the_balances() {
    let s = setup(Behaviour::Fee(100));
    let (from, to) = (s.alice.clone(), s.bob.clone());

    s.coin.transfer(&s.alice, &s.bob, &500);
    assert_eq!(
        s.e.events().all(),
        std::vec![
            TransferWithAmountOnly {
                from: from.clone(),
                to: to.clone(),
                amount: 495
            }
            .to_xdr(&s.e, &s.id),
            Burn {
                from: from.clone(),
                amount: 5
            }
            .to_xdr(&s.e, &s.id),
        ]
    );

    s.coin.mint(&s.bob, &7);
    assert_eq!(
        s.e.events().all(),
        std::vec![MintWithAmountOnly {
            to: to.clone(),
            amount: 7
        }
        .to_xdr(&s.e, &s.id)]
    );

    s.coin.approve(&s.alice, &s.spender, &9, &100);
    assert_eq!(
        s.e.events().all(),
        std::vec![Approve {
            from: from.clone(),
            spender: s.spender.clone(),
            amount: 9,
            live_until_ledger: 100
        }
        .to_xdr(&s.e, &s.id)]
    );

    s.coin.set_behaviour(&Behaviour::Normal);
    let muxed = MuxedAddress::new(to.clone(), 42_u64);
    s.coin.transfer(&s.alice, &muxed, &3);
    assert_eq!(
        s.e.events().all(),
        std::vec![Transfer {
            from,
            to,
            to_muxed_id: Some(42),
            amount: 3
        }
        .to_xdr(&s.e, &s.id)]
    );
}

#[test]
fn balances_are_kept_alive() {
    let s = setup(Behaviour::Normal);
    let ttl = s.e.as_contract(&s.id, || {
        s.e.storage()
            .persistent()
            .get_ttl(&Key::Balance(s.alice.clone()))
    });
    assert_eq!(ttl, KEEP_FOR);
}

#[test]
fn it_describes_itself() {
    let s = setup(Behaviour::Normal);
    assert_eq!(s.coin.decimals(), 7);
    assert_eq!(s.coin.symbol(), String::from_str(&s.e, "ODD"));
}
