//! What is timed: every golden picture and example, and larger flows made here.

use std::path::{Path, PathBuf};

/// How many boxes the made ones have. The layout does less from 40 up.
const SIZES: [usize; 4] = [20, 39, 40, 80];

/// A chain where some steps are skipped and some edges lead back.
fn mesh(boxes: usize, routing: &str) -> String {
    let steps = (0..boxes).map(|i| format!("n{i}: Step {i}\n"));
    let edges = (0..boxes - 1).map(|i| {
        let from = if i % 4 == 3 { i - 2 } else { i };
        let back = if i % 7 == 5 { format!("n{i} -> n{}\n", i - 3) } else { String::new() };
        format!("n{from} -> n{}\n{back}", i + 1)
    });
    let title = format!("{boxes} steps in a row, some skipped and some done again.");
    format!("flow\ntitle: {title}\nrouting: {routing}\n\n{}", steps.chain(edges).collect::<String>())
}

/// Every source there is to time, the made ones written to `made`.
pub fn all(root: &Path, made: &Path) -> std::io::Result<Vec<PathBuf>> {
    std::fs::create_dir_all(made)?;
    for boxes in SIZES {
        for routing in ["curved", "orthogonal"] {
            std::fs::write(made.join(format!("mesh-{boxes}-{routing}.diagram")), mesh(boxes, routing))?;
        }
    }
    let mut sources = vec![];
    for folder in [&root.join("golden"), &root.join("examples"), made] {
        let mut here: Vec<PathBuf> = std::fs::read_dir(folder)?.map(|e| e.map(|e| e.path())).collect::<Result<_, _>>()?;
        here.retain(|p| p.extension().is_some_and(|e| e == "diagram"));
        here.sort();
        sources.append(&mut here);
    }
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_made_sources_draw() {
        for boxes in SIZES {
            for routing in ["curved", "orthogonal"] {
                let source = mesh(boxes, routing);
                let drawn = diagrams::parse(&source).unwrap_or_else(|e| panic!("{e}\n{source}")).render();
                assert!(drawn.contains(&format!("Step {}", boxes - 1)));
            }
        }
    }
}
