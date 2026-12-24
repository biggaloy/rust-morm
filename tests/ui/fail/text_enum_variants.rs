// Step 56, T-0182 (R-1056): a TextEnum with two `#[text_enum(unknown)]`
// variants, or a variant that isn't a unit variant, doesn't compile.
// covers: T-0182, R-1056
use morm::TextEnum;

#[derive(TextEnum)]
enum TwoUnknown {
    Happy,
    #[text_enum(unknown)]
    One,
    #[text_enum(unknown)]
    Two,
}

#[derive(TextEnum)]
enum NotUnit {
    Happy,
    Mood { level: u8 },
}

fn main() {}
