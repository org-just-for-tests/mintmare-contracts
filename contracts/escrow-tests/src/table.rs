//! One test per row. Each shows what the careless escrow does, then what the careful one does.
use crate::ledger::{account, trust, Classic};
use example_careful::{CarefulEscrow, CarefulEscrowClient, Error as Careful};
use example_careless::{CarelessEscrow, CarelessEscrowClient};
use oddcoin::{Behaviour, OddCoin, OddCoinArgs, OddCoinClient};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags},
    token::TokenClient,
    vec, Address, Env, InvokeError, String,
};

// Error numbers of the built-in asset contract (section 2.2).
const BALANCE_TOO_LOW: u32 = 10;
const NOT_AUTHORISED: u32 = 11;
const NO_TRUSTLINE: u32 = 13;
const GOOD: u8 = 1;
const BAD: u8 = 2;

fn env() -> Env {
    let e = Env::default();
    e.mock_all_auths();
    e
}

fn careless<'a>(e: &Env) -> CarelessEscrowClient<'a> {
    CarelessEscrowClient::new(e, &e.register(CarelessEscrow, ()))
}

fn careful<'a>(e: &Env) -> CarefulEscrowClient<'a> {
    CarefulEscrowClient::new(e, &e.register(CarefulEscrow, ()))
}

/// The failure a call ends with when the token, not the escrow, raised `code`.
fn failed_with<T: std::fmt::Debug, E: std::fmt::Debug, F: std::fmt::Debug>(
    result: Result<Result<T, E>, Result<F, InvokeError>>,
    code: u32,
) {
    let shown = format!("{result:?}");
    assert!(
        matches!(result, Err(Err(InvokeError::Contract(found))) if found == code),
        "expected error {code}, got {shown}"
    );
}

struct Funded {
    token: Classic,
    payer: Address,
    good: Address,
    bad: Address,
}

/// A classic asset, a payer holding 1,000 and two payees. `bad` opts in only if asked to.
fn funded(e: &Env, flags: &[IssuerFlags], bad_trusts: bool) -> Funded {
    let token = Classic::new(e, flags);
    let payer = Address::generate(e);
    let good = account(e, GOOD);
    let bad = account(e, BAD);
    trust(e, GOOD, &token.asset, true);
    if bad_trusts {
        trust(e, BAD, &token.asset, true);
    }
    token.admin(e).mint(&payer, &1000);
    Funded {
        token,
        payer,
        good,
        bad,
    }
}

fn odd<'a>(e: &Env, decimals: u32, behaviour: Behaviour) -> OddCoinClient<'a> {
    let admin = Address::generate(e);
    let symbol = String::from_str(e, "ODD");
    let args = OddCoinArgs::__constructor(&admin, &symbol, &decimals, &behaviour);
    OddCoinClient::new(e, &e.register(OddCoin, args))
}

#[test]
fn payee_without_a_trustline() {
    for bad_first in [false, true] {
        let e = env();
        let f = funded(&e, &[], false);
        let order = |f: &Funded| {
            let (first, second) = if bad_first {
                (&f.bad, &f.good)
            } else {
                (&f.good, &f.bad)
            };
            vec![&e, first.clone(), second.clone()]
        };

        let escrow = careless(&e);
        escrow.deposit(&f.token.address, &f.payer, &1000);
        failed_with(escrow.try_payout(&order(&f)), NO_TRUSTLINE);
        assert_eq!(f.token.balance(&e, &f.good), 0);

        f.token.admin(&e).mint(&f.payer, &1000);
        let escrow = careful(&e);
        escrow.deposit(&f.token.address, &f.payer, &1000);
        assert_eq!(escrow.payout(&order(&f)), 1);
        assert_eq!(f.token.balance(&e, &f.good), 500);
        assert_eq!(escrow.try_claim(&f.bad), Err(Ok(Careful::StillBlocked)));
        trust(&e, BAD, &f.token.asset, true);
        assert_eq!(escrow.claim(&f.bad), 500);
        assert_eq!(f.token.balance(&e, &f.bad), 500);
    }
}

#[test]
fn payee_is_frozen() {
    let e = env();
    let f = funded(&e, &[IssuerFlags::RevocableFlag], true);
    let payees = vec![&e, f.good.clone(), f.bad.clone()];
    let first = careless(&e);
    first.deposit(&f.token.address, &f.payer, &1000);
    f.token.admin(&e).mint(&f.payer, &1000);
    let second = careful(&e);
    second.deposit(&f.token.address, &f.payer, &1000);
    f.token.admin(&e).set_authorized(&f.bad, &false);

    failed_with(first.try_payout(&payees), NOT_AUTHORISED);
    assert_eq!(f.token.balance(&e, &f.good), 0);

    assert_eq!(second.payout(&payees), 1);
    assert_eq!(f.token.balance(&e, &f.good), 500);
    f.token.admin(&e).set_authorized(&f.bad, &true);
    assert_eq!(second.claim(&f.bad), 500);
}

#[test]
fn issuer_claws_back_400_of_1000() {
    let e = env();
    let flags = [IssuerFlags::RevocableFlag, IssuerFlags::ClawbackEnabledFlag];
    let f = funded(&e, &flags, true);
    let payees = vec![&e, f.good.clone(), f.bad.clone()];
    let first = careless(&e);
    first.deposit(&f.token.address, &f.payer, &1000);
    f.token.admin(&e).mint(&f.payer, &1000);
    let second = careful(&e);
    second.deposit(&f.token.address, &f.payer, &1000);
    f.token.admin(&e).clawback(&first.address, &400);
    f.token.admin(&e).clawback(&second.address, &400);

    assert_eq!(
        (first.held(), f.token.balance(&e, &first.address)),
        (1000, 600)
    );
    failed_with(first.try_payout(&payees), BALANCE_TOO_LOW);

    second.payout(&payees);
    assert_eq!(
        (f.token.balance(&e, &f.good), f.token.balance(&e, &f.bad)),
        (300, 300)
    );
}

#[test]
fn token_takes_a_one_percent_fee() {
    let e = env();
    let token = odd(&e, 7, Behaviour::Fee(100));
    let (payer, good, bad) = (
        Address::generate(&e),
        Address::generate(&e),
        Address::generate(&e),
    );
    token.mint(&payer, &2000);
    let payees = vec![&e, good.clone(), bad.clone()];

    let first = careless(&e);
    first.deposit(&token.address, &payer, &1000);
    assert_eq!((first.held(), token.balance(&first.address)), (1000, 990));
    assert!(first.try_payout(&payees).is_err());

    let second = careful(&e);
    assert_eq!(second.deposit(&token.address, &payer, &1000), 990);
    assert_eq!(second.payout(&payees), 0);
    // The fee is taken again on the way out: 495 becomes 491 (4.95 rounds down to 4).
    assert_eq!((token.balance(&good), token.balance(&bad)), (491, 491));
}

#[test]
fn contract_not_approved_by_the_issuer() {
    let e = env();
    let token = Classic::new(&e, &[IssuerFlags::RequiredFlag, IssuerFlags::RevocableFlag]);
    let payer = Address::generate(&e);
    token.admin(&e).set_authorized(&payer, &true);
    token.admin(&e).mint(&payer, &2000);

    let first = careless(&e);
    failed_with(
        first.try_deposit(&token.address, &payer, &1000),
        NOT_AUTHORISED,
    );
    let second = careful(&e);
    failed_with(
        second.try_deposit(&token.address, &payer, &1000),
        NOT_AUTHORISED,
    );
    assert_eq!(
        (first.held(), second.held(), token.balance(&e, &payer)),
        (0, 0, 2000)
    );

    token.admin(&e).set_authorized(&first.address, &true);
    token.admin(&e).set_authorized(&second.address, &true);
    assert_eq!(first.deposit(&token.address, &payer, &1000), 1000);
    assert_eq!(second.deposit(&token.address, &payer, &1000), 1000);
}

#[test]
fn nothing_arrives_but_the_token_says_ok() {
    let e = env();
    let token = odd(&e, 7, Behaviour::Noop);
    let payer = Address::generate(&e);
    token.mint(&payer, &1000);

    let first = careless(&e);
    first.deposit(&token.address, &payer, &1000);
    assert_eq!((first.held(), token.balance(&first.address)), (1000, 0));

    let second = careful(&e);
    let refused = second.try_deposit(&token.address, &payer, &1000);
    assert_eq!(refused, Err(Ok(Careful::NothingReceived)));
    assert_eq!((second.held(), token.balance(&payer)), (0, 1000));
}

#[test]
fn token_crashes_on_payout() {
    let e = env();
    let token = odd(&e, 7, Behaviour::Normal);
    let (payer, good, bad) = (
        Address::generate(&e),
        Address::generate(&e),
        Address::generate(&e),
    );
    token.mint(&payer, &2000);
    let payees = vec![&e, good.clone(), bad.clone()];
    let first = careless(&e);
    first.deposit(&token.address, &payer, &1000);
    let second = careful(&e);
    second.deposit(&token.address, &payer, &1000);
    token.set_behaviour(&Behaviour::Trap);

    assert!(first.try_payout(&payees).is_err());
    assert_eq!((first.held(), token.balance(&first.address)), (1000, 1000));
    assert_eq!(second.payout(&payees), 2);
    assert_eq!(token.balance(&second.address), 1000);

    token.set_behaviour(&Behaviour::Normal);
    first.payout(&payees);
    assert_eq!((token.balance(&good), token.balance(&bad)), (500, 500));
    assert_eq!(second.claim(&good), 500);
    assert_eq!(second.claim(&bad), 500);
    assert_eq!((token.balance(&good), token.balance(&bad)), (1000, 1000));
}

#[test]
fn no_decimals_and_eighteen() {
    for decimals in [0, 18] {
        let e = env();
        let token = odd(&e, decimals, Behaviour::Normal);
        // An odd amount, so that splitting in two leaves something over (section 9.3).
        let amount = 1000 * 10_i128.pow(decimals) + 1;
        let payer = Address::generate(&e);
        token.mint(&payer, &(2 * amount));

        for careful_one in [false, true] {
            let (good, bad) = (Address::generate(&e), Address::generate(&e));
            let payees = vec![&e, good.clone(), bad.clone()];
            let escrow_address = if careful_one {
                let escrow = careful(&e);
                escrow.deposit(&token.address, &payer, &amount);
                escrow.payout(&payees);
                escrow.address
            } else {
                let escrow = careless(&e);
                escrow.deposit(&token.address, &payer, &amount);
                escrow.payout(&payees);
                escrow.address
            };
            let balance = |who: &Address| TokenClient::new(&e, &token.address).balance(who);
            assert_eq!(
                (balance(&good), balance(&bad)),
                (amount / 2, amount / 2 + 1)
            );
            assert_eq!(balance(&escrow_address), 0);
        }
    }
}

#[test]
fn token_starts_lying_after_the_deposit() {
    let e = env();
    let token = odd(&e, 7, Behaviour::Normal);
    let (payer, good, bad) = (
        Address::generate(&e),
        Address::generate(&e),
        Address::generate(&e),
    );
    token.mint(&payer, &2000);
    let payees = vec![&e, good.clone(), bad.clone()];
    let first = careless(&e);
    first.deposit(&token.address, &payer, &1000);
    let second = careful(&e);
    second.deposit(&token.address, &payer, &1000);
    token.set_behaviour(&Behaviour::Noop);

    first.payout(&payees);
    assert_eq!((first.held(), token.balance(&first.address)), (0, 1000));
    assert_eq!(second.payout(&payees), 2);
    assert_eq!(second.try_claim(&good), Err(Ok(Careful::StillBlocked)));

    token.set_behaviour(&Behaviour::Normal);
    first.payout(&payees);
    assert_eq!((token.balance(&good), token.balance(&bad)), (0, 0));
    assert_eq!(second.claim(&good), 500);
    assert_eq!(second.claim(&bad), 500);
    assert_eq!((token.balance(&good), token.balance(&bad)), (500, 500));
}

#[test]
fn a_refund_from_a_lying_token_is_kept_for_later() {
    let e = env();
    let token = odd(&e, 7, Behaviour::Normal);
    let payer = Address::generate(&e);
    token.mint(&payer, &1000);
    let escrow = careful(&e);
    escrow.deposit(&token.address, &payer, &1000);
    token.set_behaviour(&Behaviour::Noop);

    assert_eq!(escrow.refund(), 1);
    assert_eq!(escrow.try_claim(&payer), Err(Ok(Careful::StillBlocked)));
    token.set_behaviour(&Behaviour::Normal);
    assert_eq!(escrow.claim(&payer), 1000);
    assert_eq!(token.balance(&payer), 1000);
}

#[test]
fn balance_grows_after_the_deposit() {
    let e = env();
    let token = odd(&e, 7, Behaviour::Normal);
    let payer = Address::generate(&e);
    token.mint(&payer, &2000);

    for careful_one in [false, true] {
        let (good, bad) = (Address::generate(&e), Address::generate(&e));
        let payees = vec![&e, good.clone(), bad.clone()];
        let escrow_address = if careful_one {
            let escrow = careful(&e);
            escrow.deposit(&token.address, &payer, &1000);
            token.mint(&escrow.address, &100);
            assert_eq!(escrow.payout(&payees), 0);
            escrow.address
        } else {
            let escrow = careless(&e);
            escrow.deposit(&token.address, &payer, &1000);
            token.mint(&escrow.address, &100);
            escrow.payout(&payees);
            escrow.address
        };
        assert_eq!((token.balance(&good), token.balance(&bad)), (500, 500));
        assert_eq!(token.balance(&escrow_address), 100);
    }
}

#[test]
fn a_deposit_of_ten_to_the_thirty_five() {
    let e = env();
    let token = odd(&e, 18, Behaviour::Normal);
    let amount = 10_i128.pow(35);
    let (payer, good, bad) = (
        Address::generate(&e),
        Address::generate(&e),
        Address::generate(&e),
    );
    token.mint(&payer, &(2 * amount));
    let payees = vec![&e, good.clone(), bad.clone()];

    let first = careless(&e);
    first.deposit(&token.address, &payer, &amount);
    assert!(first.try_payout(&payees).is_err());
    assert_eq!(token.balance(&first.address), amount);

    let second = careful(&e);
    second.deposit(&token.address, &payer, &amount);
    assert_eq!(second.payout(&payees), 0);
    assert_eq!(
        (token.balance(&good), token.balance(&bad)),
        (amount / 2, amount / 2)
    );
}
