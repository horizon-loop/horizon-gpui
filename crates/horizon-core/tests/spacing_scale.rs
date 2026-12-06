//! Padding rule P1 (skills/horizon-gpui/references/padding.md): every padding, gap and margin literal in a library
//! crate is on the spacing scale, or carries its reason. Off-scale values are where "almost right" padding comes
//! from: 14 beside 12 and 16, 5 beside 4 and 6. A value that must be off the scale (a 1px optical nudge, a web px
//! ported for fidelity) says so on its line or the line above: `// optical: <why>` or `// web: <source>`.

use std::fs;
use std::path::{Path, PathBuf};

/// The spacing scale in px.
const SCALE: [f32; 13] = [0., 2., 4., 6., 8., 10., 12., 16., 20., 24., 32., 40., 48.];

/// Style methods that set padding, gap or margin.
const METHODS: [&str; 17] =
    ["p", "px", "py", "pt", "pr", "pb", "pl", "gap", "gap_x", "gap_y", "m", "mx", "my", "mt", "mr", "mb", "ml"];

const MARKERS: [&str; 2] = ["// optical:", "// web:"];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every `.<method>(px(<number>))` on `line`, as (method, value).
fn literals(line: &str) -> Vec<(&str, f32)> {
    let mut found = Vec::new();
    // `sp(..)` (scaled by the UI scale) and `px(..)` literals alike are regular-scale values.
    for (method, wrap) in METHODS.iter().flat_map(|m| [(*m, "px"), (*m, "sp")]) {
        let needle = format!(".{method}({wrap}(");
        let mut rest = line;
        while let Some(at) = rest.find(&needle) {
            let after = &rest[at + needle.len()..];
            let end = after.find(')').unwrap_or(after.len());
            if let Ok(value) = after[..end].trim_end_matches('.').parse::<f32>() {
                found.push((method, value));
            }
            rest = &after[end..];
        }
    }
    found
}

#[test]
fn padding_gap_and_margin_literals_are_on_the_scale() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for entry in fs::read_dir(crates).unwrap().flatten() {
        let name = entry.file_name();
        let src = entry.path().join("src");
        // Library crates only: the kitchensink's demo scaffolding and test harnesses are not UI that ships.
        if name.to_string_lossy().starts_with("horizon") && src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    files.sort();

    let mut off_scale = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (ix, line) in lines.iter().enumerate() {
            let marked = |l: &str| MARKERS.iter().any(|m| l.contains(m));
            if marked(line) || ix > 0 && marked(lines[ix - 1]) {
                continue;
            }
            for (method, value) in literals(line) {
                if !SCALE.contains(&value) {
                    let path = file.strip_prefix(crates).unwrap().display();
                    off_scale.push(format!("  {path}:{}  .{method}(px({value}))", ix + 1));
                }
            }
        }
    }
    assert!(
        off_scale.is_empty(),
        "padding, gap and margin must come from {SCALE:?}; snap these to the scale, or put `// optical: <why>` / \
         `// web: <source>` on the line or the line above (skills/horizon-gpui/references/padding.md, P1):\n{}",
        off_scale.join("\n")
    );
}
