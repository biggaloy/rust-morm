//! Step 28's fixture: models no code references. Only morm-mgr names this
//! crate, with `use morm_mgr_audit as _;`, which keeps the linker from
//! dropping it with its models (proof 10).

/// What happened. MGRMARK-audit-entry
#[morm::model(table = "audit_entry", schema = "audit", base = "bare")]
pub struct Entry {
    #[col(pk)]
    pub seq: i64,
    pub action: String,
}

/// A second model in the same crate. MGRMARK-audit-login
#[morm::model(table = "login", schema = "audit")]
pub struct Login {
    pub who: String,
}
