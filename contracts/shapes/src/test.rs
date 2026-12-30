use super::{Shapes, ShapesArgs, ShapesClient, Summary};
use soroban_sdk::{testutils::Address as _, Address, Env, Symbol};

#[test]
fn it_keeps_the_owner_it_was_made_with() {
    let e = Env::default();
    let owner = Address::generate(&e);
    let note: Option<Symbol> = None;
    let id = e.register(Shapes, ShapesArgs::__constructor(&owner, &note));
    let shapes = ShapesClient::new(&e, &id);
    assert_eq!(shapes.summary(), Summary { owner, held: 7 });
    assert_eq!(shapes.pair(&5, &Some(9)), (5, Some(9)));
}
