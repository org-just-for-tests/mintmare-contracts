use super::{CarefulEscrow, CarefulEscrowClient, Error};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags},
    token::{StellarAssetClient, TokenClient},
    Address, Env, Vec,
};

#[test]
fn it_refuses_what_it_cannot_do() {
    let e = Env::default();
    e.mock_all_auths();
    let token = e
        .register_stellar_asset_contract_v2(Address::generate(&e))
        .address();
    let payer = Address::generate(&e);
    StellarAssetClient::new(&e, &token).mint(&payer, &1000);
    let escrow = CarefulEscrowClient::new(&e, &e.register(CarefulEscrow, ()));
    let nobody: Vec<Address> = Vec::new(&e);

    assert_eq!(escrow.try_payout(&nobody), Err(Ok(Error::NotFunded)));
    assert_eq!(escrow.try_claim(&payer), Err(Ok(Error::NothingOwed)));
    assert_eq!(
        escrow.try_deposit(&token, &payer, &0),
        Err(Ok(Error::NothingReceived))
    );
    assert_eq!(escrow.deposit(&token, &payer, &500), 500);
    assert_eq!(
        escrow.try_deposit(&token, &payer, &500),
        Err(Ok(Error::AlreadyFunded))
    );
    assert_eq!(escrow.try_payout(&nobody), Err(Ok(Error::NoPayees)));
    assert_eq!(escrow.held(), 500);
}

#[test]
fn a_refund_waits_for_a_frozen_payer() {
    let e = Env::default();
    e.mock_all_auths();
    let asset = e.register_stellar_asset_contract_v2(Address::generate(&e));
    asset.issuer().set_flag(IssuerFlags::RevocableFlag);
    let token = asset.address();
    let admin = StellarAssetClient::new(&e, &token);
    let payer = Address::generate(&e);
    admin.mint(&payer, &1000);
    let escrow = CarefulEscrowClient::new(&e, &e.register(CarefulEscrow, ()));
    assert_eq!(escrow.try_refund(), Err(Ok(Error::NotFunded)));
    escrow.deposit(&token, &payer, &1000);
    let balance = |who: &Address| TokenClient::new(&e, &token).balance(who);

    admin.set_authorized(&payer, &false);
    assert_eq!(escrow.refund(), 1);
    assert_eq!(escrow.try_claim(&payer), Err(Ok(Error::StillBlocked)));
    assert_eq!((escrow.held(), balance(&escrow.address)), (0, 1000));

    admin.set_authorized(&payer, &true);
    assert_eq!(escrow.claim(&payer), 1000);
    assert_eq!((balance(&payer), balance(&escrow.address)), (1000, 0));
    assert_eq!(escrow.try_claim(&payer), Err(Ok(Error::NothingOwed)));
}

#[test]
fn a_refund_to_a_payer_in_good_standing_is_paid_at_once() {
    let e = Env::default();
    e.mock_all_auths();
    let token = e
        .register_stellar_asset_contract_v2(Address::generate(&e))
        .address();
    let payer = Address::generate(&e);
    StellarAssetClient::new(&e, &token).mint(&payer, &1000);
    let escrow = CarefulEscrowClient::new(&e, &e.register(CarefulEscrow, ()));
    escrow.deposit(&token, &payer, &1000);

    assert_eq!(escrow.refund(), 0);
    assert_eq!(TokenClient::new(&e, &token).balance(&payer), 1000);
    assert_eq!(escrow.held(), 0);
}
