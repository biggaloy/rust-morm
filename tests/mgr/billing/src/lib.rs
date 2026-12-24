//! Step 28's fixture: a second crate of models the app uses.

/// Invoices. MGRMARK-billing-invoice
#[morm::model(
    table = "invoice",
    schema = "billing",
    base = "common_uuid",
    storage = "fillfactor=80"
)]
pub struct Invoice {
    /// The amount, in cents. MGRMARK-billing-amount
    #[col(check = "amount_cents >= 0")]
    pub amount_cents: i64,
    #[col(index)]
    pub due: String,
}
