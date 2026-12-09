// Step 03, proof 5 (DF3 rule 2): Overrides has private fields and no public
// constructor, so only the macros build it.
use morm::Overrides;
use morm_tests::contracts::Order;

fn main() {
    let _ = Overrides::<Order> { hooks: 0, model: std::marker::PhantomData };
}
