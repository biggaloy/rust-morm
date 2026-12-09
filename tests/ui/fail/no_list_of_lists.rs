// Step 03: a list of lists isn't a parameter type; its list constants refuse
// at compile time.
use morm::Param;
use morm_tests::contracts::Id;

fn main() {
    let nested = vec![vec![Id(1)]];
    let _ = nested.cast();
}
