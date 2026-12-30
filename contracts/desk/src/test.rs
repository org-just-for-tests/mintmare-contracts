use super::{Desk, DeskClient};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags},
    token::{StellarAssetClient, TokenClient},
    Address, Env,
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
