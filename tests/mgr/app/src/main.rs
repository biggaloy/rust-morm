//! Step 28's fixture: the app. It uses models from two crates, and is built
//! as an app is, without `--cfg morm_mgr`, so it carries none of their
//! schema metadata and nothing of morm-mgr's registration (R-0045).

use morm::Model;
use morm_mgr_billing::Invoice;
use morm_mgr_shop::{Customer, Order};

fn main() {
    println!("{} {} {}", Customer::TABLE, Order::SELECT, Invoice::TABLE);
}
