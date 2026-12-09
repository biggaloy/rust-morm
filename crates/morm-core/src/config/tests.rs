#[test]
fn print_facts() {
    for s in super::settings::SETTINGS {
        println!("{:?}|{}|{}|{:?}", s.table, s.key, s.facts(), s.file_value());
    }
}
