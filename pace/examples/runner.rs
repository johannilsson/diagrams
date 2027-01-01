//! Draws each source it is given over and over, and prints its fastest time. `pace` builds this
//! once with each revision, so it uses no more of `diagrams` than `parse` and `render`.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::hint::black_box;
use std::time::{Duration, Instant};

/// How long to go on with one source, and how many times to draw it at least.
const LONG_ENOUGH: Duration = Duration::from_millis(10);
const AT_LEAST: usize = 3;

/// One line for each source: the nanoseconds and a hash of the SVG, or `-` if it does not parse.
fn main() {
    for file in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&file).expect("pace gives sources it can read");
        let Ok(diagram) = diagrams::parse(&text) else {
            println!("-");
            continue;
        };
        let mut hash = DefaultHasher::new();
        diagram.render().hash(&mut hash);

        let (mut fastest, mut drawn, start) = (Duration::MAX, 0, Instant::now());
        while drawn < AT_LEAST || start.elapsed() < LONG_ENOUGH {
            let once = Instant::now();
            if let Ok(diagram) = diagrams::parse(black_box(&text)) {
                black_box(diagram.render());
            }
            fastest = fastest.min(once.elapsed());
            drawn += 1;
        }
        println!("{} {:x}", fastest.as_nanos(), hash.finish());
    }
}
