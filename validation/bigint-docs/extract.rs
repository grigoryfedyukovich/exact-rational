#![forbid(unsafe_code)]
use std::env;
use std::fs;
use std::path::Path;

fn doc_text(line: &str) -> Option<&str> {
    let line = line.trim_start();
    let content = line
        .strip_prefix("///")
        .or_else(|| line.strip_prefix("//!"))?;
    Some(content.strip_prefix(' ').unwrap_or(content))
}

fn copy_examples(root: &Path, relative_path: &str) -> usize {
    let source = fs::read_to_string(root.join(relative_path)).expect("read upstream source");
    let lines: Vec<_> = source.lines().collect();
    let mut count = 0;
    let mut open: Option<(usize, bool)> = None;
    for (index, line) in lines.iter().enumerate() {
        if let Some((start, rust)) = open {
            let content = doc_text(line).expect("documentation fence must remain in doc comments");
            if content == "```" {
                open = None;
                if !rust {
                    continue;
                }
                let item = lines[index + 1..]
                    .iter()
                    .map(|line| line.trim_start())
                    .find(|line| {
                        !line.is_empty() && doc_text(line).is_none() && !line.starts_with("#[")
                    })
                    .expect("documented item must follow the fence");
                let symbol = if lines[start].trim_start().starts_with("//!") {
                    "crate documentation".to_owned()
                } else {
                    let signature = item.strip_prefix("pub fn ").expect("public function");
                    signature.split('(').next().unwrap().to_owned()
                };
                println!(
                    "## {relative_path}:{}–{} — {symbol}\n",
                    start + 1,
                    index + 1
                );
                for line in &lines[start..=index] {
                    println!("{}", doc_text(line).unwrap());
                }
                println!();
                count += 1;
            }
        } else if let Some(fence) = doc_text(line).and_then(|content| content.strip_prefix("```")) {
            open = Some((index, matches!(fence, "" | "rust")));
        }
    }
    assert!(
        open.is_none(),
        "unclosed documentation fence in {relative_path}"
    );
    count
}

fn main() {
    let root = env::args_os()
        .nth(1)
        .expect("usage: extract /path/to/num-bigint-0.5.1");
    let root = Path::new(&root);
    println!("# Public Rust examples from num-bigint 0.5.1\n");
    println!(
        "Copyright 2013-2014 The Rust Project Developers. Available under the Apache License, Version 2.0 or the MIT license, at your option. See LICENSE-APACHE and LICENSE-MIT.\n"
    );
    for (path, expected) in [
        ("src/lib.rs", 1),
        ("src/bigint.rs", 19),
        ("src/biguint.rs", 14),
    ] {
        assert_eq!(
            copy_examples(root, path),
            expected,
            "upstream example count for {path}"
        );
    }
}
