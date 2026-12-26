// covers: T-0021
// Step 15: db.sql() takes only sql!'s query, never a string.
use morm::Conn;

fn calls<C: Conn>(c: &C, input: String) {
    let _ = c.sql("SELECT 1");
    let _ = c.sql(input);
}

fn main() {
    let _ = calls::<morm::Db>;
}
