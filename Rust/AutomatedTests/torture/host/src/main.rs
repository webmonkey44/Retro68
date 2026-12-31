//! The reference: the torture tests on the build host.
use std::io::Write as _;

struct Out(String);
impl core::fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        self.0.push_str(s);
        Ok(())
    }
}

fn main() {
    let mut o = Out(String::new());
    torture::run(&mut o);
    std::io::stdout().write_all(o.0.as_bytes()).unwrap();
}
