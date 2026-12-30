use super::{CarefulEscrow, CarefulEscrowClient, Error};
use soroban_sdk::{testutils::Address as _, token::StellarAssetClient, Address, Env, Vec};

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
