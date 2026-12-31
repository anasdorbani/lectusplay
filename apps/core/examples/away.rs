//! A device for tests/away_test.py: `away FILE login ADDRESS NAME PASSWORD`, `away FILE also ADDRESS`, `away FILE sync`. Says how it went, where Home is for it, and the ways it knows.
use lectusplay_core::Home;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let h = Home::open(std::path::Path::new(a[0])).expect("the file cannot be opened");
    let r = match a[1..] {
        ["login", at, name, password] => h.login(at, name, password, "Phone", "phone").map(drop),
        ["also", at] => h.also(at),
        ["sync"] => h.sync().map(drop),
        _ => panic!("what?"),
    };
    println!("{r:?}\n{}", h.at());
    h.ways().iter().for_each(|w| println!("{} {} {}", if w.now { "now" } else { "-" }, if w.kind.is_empty() { "typed" } else { &w.kind }, w.at));
}
