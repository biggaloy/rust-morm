// covers: R-0223
// An app's build carries no schema metadata: only `morm-mgr`, which builds
// morm with `--cfg morm_mgr`, has `__MORM_META` (proof 10). `ci.yml` reads
// the same model's metadata in a build with that flag.
use morm_tests::models::Purchase;

fn main() {
    let _ = Purchase::__MORM_META;
}
