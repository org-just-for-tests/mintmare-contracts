//! Accounts and trustlines in the simulated ledger. A `generate`d address is a contract, which needs
//! no trustline, so the payees here are real accounts.
use soroban_sdk::{testutils::IssuerFlags, testutils::StellarAssetContract, xdr, Env, TryFromVal};
use soroban_sdk::{token::StellarAssetClient, token::TokenClient, Address};
use std::rc::Rc;

fn id(n: u8) -> xdr::AccountId {
    xdr::AccountId(xdr::PublicKey::PublicKeyTypeEd25519(xdr::Uint256([n; 32])))
}

fn add(e: &Env, key: xdr::LedgerKey, data: xdr::LedgerEntryData) {
    let entry = xdr::LedgerEntry {
        data,
        last_modified_ledger_seq: 0,
        ext: xdr::LedgerEntryExt::V0,
    };
    e.host()
        .add_ledger_entry(&Rc::new(key), &Rc::new(entry), None)
        .unwrap();
}

/// An account that exists and holds no asset yet. `n` tells accounts apart.
pub fn account(e: &Env, n: u8) -> Address {
    let account_id = id(n);
    add(
        e,
        xdr::LedgerKey::Account(xdr::LedgerKeyAccount {
            account_id: account_id.clone(),
        }),
        xdr::LedgerEntryData::Account(xdr::AccountEntry {
            account_id: account_id.clone(),
            balance: 0,
            flags: 0,
            home_domain: Default::default(),
            inflation_dest: None,
            num_sub_entries: 0,
            seq_num: xdr::SequenceNumber(0),
            thresholds: xdr::Thresholds([1; 4]),
            signers: xdr::VecM::default(),
            ext: xdr::AccountEntryExt::V0,
        }),
    );
    Address::try_from_val(e, &xdr::ScAddress::Account(account_id)).unwrap()
}

/// Opens the trustline of account `n`, authorised unless the asset needs approval.
pub fn trust(e: &Env, n: u8, asset: &StellarAssetContract, authorised: bool) {
    let asset = match asset.asset() {
        xdr::Asset::CreditAlphanum4(a) => xdr::TrustLineAsset::CreditAlphanum4(a),
        other => panic!("unexpected asset {other:?}"),
    };
    let flags = if authorised {
        xdr::TrustLineFlags::AuthorizedFlag as u32
    } else {
        0
    };
    add(
        e,
        xdr::LedgerKey::Trustline(xdr::LedgerKeyTrustLine {
            account_id: id(n),
            asset: asset.clone(),
        }),
        xdr::LedgerEntryData::Trustline(xdr::TrustLineEntry {
            account_id: id(n),
            asset,
            balance: 0,
            limit: i64::MAX,
            flags,
            ext: xdr::TrustLineEntryExt::V0,
        }),
    );
}

/// A built-in asset contract with its own issuer. Flags are set before anyone holds it.
pub struct Classic {
    pub asset: StellarAssetContract,
    pub address: Address,
}

impl Classic {
    pub fn new(e: &Env, flags: &[IssuerFlags]) -> Self {
        let admin = <Address as soroban_sdk::testutils::Address>::generate(e);
        let asset = e.register_stellar_asset_contract_v2(admin);
        for flag in flags {
            asset.issuer().set_flag(*flag);
        }
        let address = asset.address();
        Self { asset, address }
    }

    pub fn admin<'a>(&self, e: &Env) -> StellarAssetClient<'a> {
        StellarAssetClient::new(e, &self.address)
    }

    pub fn balance(&self, e: &Env, who: &Address) -> i128 {
        TokenClient::new(e, &self.address).balance(who)
    }
}
