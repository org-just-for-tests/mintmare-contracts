use super::{Desk, DeskClient};
use oddcoin::{Behaviour, OddCoin, OddCoinArgs};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags},
    token::{StellarAssetClient, TokenClient},
    Address, Env, String,
};

#[test]
fn anyone_can_use_the_admin_role_that_desk_holds() {
    let e = Env::default();
    e.mock_all_auths();
    let asset = e.register_stellar_asset_contract_v2(Address::generate(&e));
    asset.issuer().set_flag(IssuerFlags::RevocableFlag);
    asset.issuer().set_flag(IssuerFlags::ClawbackEnabledFlag);
    let desk = DeskClient::new(&e, &e.register(Desk, ()));
    StellarAssetClient::new(&e, &asset.address()).set_admin(&desk.address);

    // No mocked permissions from here: Desk itself is the caller the asset contract accepts.
    e.set_auths(&[]);
    let token = TokenClient::new(&e, &asset.address());
    let admin = StellarAssetClient::new(&e, &asset.address());
    let someone = Address::generate(&e);

    desk.drip(&asset.address(), &someone, &100);
    desk.claw(&asset.address(), &someone, &40);
    assert_eq!(token.balance(&someone), 60);
    desk.freeze(&asset.address(), &someone);
    assert!(!admin.authorized(&someone));
    desk.thaw(&asset.address(), &someone);
    assert!(admin.authorized(&someone));

    // Going around Desk is refused.
    assert!(admin.try_mint(&someone, &1).is_err());
}

/// An OddCoin with Desk as its admin, and 1,000 dripped to someone.
fn odd<'a>(
    e: &Env,
    desk: &DeskClient<'a>,
    symbol: &str,
    behaviour: Behaviour,
) -> (Address, Address) {
    let symbol = String::from_str(e, symbol);
    let args = OddCoinArgs::__constructor(&desk.address, &symbol, &7, &behaviour);
    let token = e.register(OddCoin, args);
    let someone = Address::generate(e);
    desk.drip(&token, &someone, &1000);
    (token, someone)
}

#[test]
fn anyone_can_switch_trap_on_and_off() {
    let e = Env::default();
    let desk = DeskClient::new(&e, &e.register(Desk, ()));
    // No mocked permissions: Desk itself is the admin that OddCoin accepts.
    let (token, someone) = odd(&e, &desk, "TRAP", Behaviour::Normal);
    let other = Address::generate(&e);
    let client = TokenClient::new(&e, &token);
    let send = || client.mock_all_auths().try_transfer(&someone, &other, &100);

    assert!(send().is_ok());
    desk.trap(&token);
    let failed = send().unwrap_err().unwrap();
    assert_eq!(failed, soroban_sdk::Error::from_contract_error(4));
    desk.calm(&token);
    assert!(send().is_ok());
    assert_eq!(client.balance(&other), 200);
}

#[test]
fn no_other_token_can_be_switched() {
    let e = Env::default();
    let desk = DeskClient::new(&e, &e.register(Desk, ()));
    let (fee, someone) = odd(&e, &desk, "FEE", Behaviour::Fee(100));
    let refused = Err(Ok(soroban_sdk::Error::from_contract_error(
        super::Error::NotTheTrapToken as u32,
    )));
    assert_eq!(desk.try_calm(&fee), refused);
    assert_eq!(desk.try_trap(&fee), refused);
    // Still 1% short.
    let other = Address::generate(&e);
    let client = TokenClient::new(&e, &fee);
    client.mock_all_auths().transfer(&someone, &other, &1000);
    assert_eq!(client.balance(&other), 990);
}
