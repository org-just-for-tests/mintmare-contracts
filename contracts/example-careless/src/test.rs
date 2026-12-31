use super::{CarelessEscrow, CarelessEscrowClient, Error};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags},
    token::{StellarAssetClient, TokenClient},
    vec, Address, Env, Vec,
};

// With a good token it works, which is why the mistakes go unnoticed.
#[test]
fn with_a_good_token_it_pays_everyone() {
    let e = Env::default();
    e.mock_all_auths();
    let token = e
        .register_stellar_asset_contract_v2(Address::generate(&e))
        .address();
    let (payer, one, two) = (
        Address::generate(&e),
        Address::generate(&e),
        Address::generate(&e),
    );
    StellarAssetClient::new(&e, &token).mint(&payer, &1001);
    let escrow = CarelessEscrowClient::new(&e, &e.register(CarelessEscrow, ()));
    let nobody: Vec<Address> = Vec::new(&e);

    assert_eq!(escrow.try_payout(&nobody), Err(Ok(Error::NotFunded)));
    escrow.deposit(&token, &payer, &1001);
    assert_eq!(
        escrow.try_deposit(&token, &payer, &1),
        Err(Ok(Error::AlreadyFunded))
    );
    assert_eq!(escrow.try_payout(&nobody), Err(Ok(Error::NoPayees)));
    escrow.payout(&vec![&e, one.clone(), two.clone()]);

    let balance = |who: &Address| TokenClient::new(&e, &token).balance(who);
    assert_eq!((balance(&one), balance(&two)), (500, 501));
    assert_eq!(escrow.held(), 0);
}

// The mistake in `refund`: a payer who cannot be paid loses the money for good.
#[test]
fn a_refund_to_a_frozen_payer_is_lost() {
    let e = Env::default();
    e.mock_all_auths();
    let asset = e.register_stellar_asset_contract_v2(Address::generate(&e));
    asset.issuer().set_flag(IssuerFlags::RevocableFlag);
    let token = asset.address();
    let admin = StellarAssetClient::new(&e, &token);
    let payer = Address::generate(&e);
    admin.mint(&payer, &1000);
    let escrow = CarelessEscrowClient::new(&e, &e.register(CarelessEscrow, ()));
    assert_eq!(escrow.try_refund(), Err(Ok(Error::NotFunded)));
    escrow.deposit(&token, &payer, &1000);

    admin.set_authorized(&payer, &false);
    escrow.refund();
    admin.set_authorized(&payer, &true);
    escrow.refund();

    let balance = |who: &Address| TokenClient::new(&e, &token).balance(who);
    assert_eq!((balance(&payer), balance(&escrow.address)), (0, 1000));
    assert_eq!(escrow.held(), 0);
}
