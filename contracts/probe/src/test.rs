use super::{Error, Probe, ProbeClient};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags},
    token::{StellarAssetClient, TokenClient},
    Address, Env,
};

#[test]
fn check_returns_the_amount_or_its_own_error() {
    let e = Env::default();
    let probe = ProbeClient::new(&e, &e.register(Probe, ()));
    assert_eq!(probe.check(&5, &false), 5);
    assert_eq!(probe.try_check(&5, &true), Err(Ok(Error::Refused)));
}

#[test]
fn pass_on_moves_tokens_and_fails_when_the_sender_is_frozen() {
    let e = Env::default();
    e.mock_all_auths();
    let asset = e.register_stellar_asset_contract_v2(Address::generate(&e));
    asset.issuer().set_flag(IssuerFlags::RevocableFlag);
    let admin = StellarAssetClient::new(&e, &asset.address());
    let token = TokenClient::new(&e, &asset.address());
    let probe = ProbeClient::new(&e, &e.register(Probe, ()));
    let (from, to) = (Address::generate(&e), Address::generate(&e));
    admin.mint(&from, &100);

    assert_eq!(probe.pass_on(&asset.address(), &from, &to, &10), 10);
    assert_eq!(token.balance(&to), 10);

    admin.set_authorized(&from, &false);
    assert!(probe
        .try_pass_on(&asset.address(), &from, &to, &10)
        .is_err());
    assert_eq!(token.balance(&from), 90);
}

#[test]
fn give_pays_out_of_what_the_probe_holds() {
    let e = Env::default();
    e.mock_all_auths();
    let token = e
        .register_stellar_asset_contract_v2(Address::generate(&e))
        .address();
    let probe = ProbeClient::new(&e, &e.register(Probe, ()));
    let to = Address::generate(&e);
    StellarAssetClient::new(&e, &token).mint(&probe.address, &100);

    probe.give(&token, &to, &40);
    let balance = |who: &Address| TokenClient::new(&e, &token).balance(who);
    assert_eq!((balance(&probe.address), balance(&to)), (60, 40));
}
