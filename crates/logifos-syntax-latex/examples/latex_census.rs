//! The LaTeX crate's corpus censuses, over a directory of `.tex` sources
//! (the KaTeX screenshotter export under `corpus/reference/katex/derived`).
//!
//! ```text
//! cargo run -p logifos-syntax-latex --example latex_census -- roundtrip  [dir]
//! cargo run -p logifos-syntax-latex --example latex_census -- vocabulary [dir]
//! cargo run -p logifos-syntax-latex --example latex_census -- refusers   [dir]
//! cargo run -p logifos-syntax-latex --example latex_census -- ops        [dir]
//! ```
//!
//! - `roundtrip`: the crate's law over the whole directory — every
//!   transformable source must survive parse → transform → write →
//!   reparse → transform as the identical Formula; counts passes,
//!   refusals by stage and mismatches with the first differing path.
//! - `vocabulary`: the commands and environments that appear in the
//!   sources whose transform refuses, by corpus weight — the batch
//!   planner for widening the command vocabulary.
//! - `refusers`: per-token minimal refusers plus a histogram of the
//!   transform's messages — which leaf command actually refuses.
//! - `ops`: the operator spellings inside sources whose write refuses —
//!   the writer's spelling gaps.

use logifos_model::Formula;
use logifos_syntax_latex::{parse, transform, write, Token};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn sources(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).expect("the corpus directory exists") {
        let path = entry.expect("readable").path();
        if path.extension().and_then(|e| e.to_str()) == Some("tex") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            out.push((name, std::fs::read_to_string(&path).expect("readable")));
        }
    }
    out.sort();
    out
}

fn children(a: &Formula) -> Option<Vec<Formula>> {
    Some(match a {
        Formula::Sequence(v) | Formula::Style(v) | Formula::Phantom(v) => v.clone(),
        Formula::Fraction(x, y) | Formula::Bevelled(x, y) => {
            vec![x.as_ref().clone(), y.as_ref().clone()]
        }
        Formula::Superscript(x, y)
        | Formula::Subscript(x, y)
        | Formula::Under(x, y)
        | Formula::Over(x, y)
        | Formula::Root(x, y) => {
            vec![x.as_ref().clone(), y.as_ref().clone()]
        }
        Formula::SubSup(x, y, z) | Formula::UnderOver(x, y, z) => {
            vec![x.as_ref().clone(), y.as_ref().clone(), z.as_ref().clone()]
        }
        Formula::Styled { content, .. } | Formula::Menclose { content, .. } => {
            vec![content.as_ref().clone()]
        }
        Formula::Table(rows, _) => rows.iter().flatten().cloned().collect(),
        _ => return None,
    })
}

fn diff(a: &Formula, b: &Formula, path: String) -> Option<String> {
    if a == b {
        return None;
    }
    if let (Some(x), Some(y)) = (children(a), children(b)) {
        if x.len() != y.len() {
            return Some(format!("{path}: len {} vs {}", x.len(), y.len()));
        }
        for (index, (xa, yb)) in x.iter().zip(y.iter()).enumerate() {
            if let Some(found) = diff(xa, yb, format!("{path}/{index}")) {
                return Some(found);
            }
        }
    }
    Some(format!(
        "{path}: {} vs {}",
        format!("{a:?}").chars().take(90).collect::<String>(),
        format!("{b:?}").chars().take(90).collect::<String>()
    ))
}

fn roundtrip(dir: &Path) {
    let mut pass = 0;
    let mut transform_refused = 0;
    let mut write_refused = 0;
    let mut mismatches = 0;
    for (name, source) in sources(dir) {
        let tokens = match parse(&source) {
            Ok(t) => t,
            Err(_) => continue,
        };
        let formula = match transform(&tokens) {
            Ok(f) => f,
            Err(_) => {
                transform_refused += 1;
                continue;
            }
        };
        let written = match write(&formula) {
            Ok(w) => w,
            Err(_) => {
                write_refused += 1;
                continue;
            }
        };
        let reparsed = match parse(&written) {
            Ok(t) => t,
            Err(_) => {
                mismatches += 1;
                println!("== {name} REPARSE-FAIL: {written}");
                continue;
            }
        };
        match transform(&reparsed) {
            Ok(again) if again == formula => pass += 1,
            Ok(again) => {
                mismatches += 1;
                let found = diff(&formula, &again, String::new()).unwrap_or_default();
                println!("== {name}\n  wrote : {written}\n  diff  : {found}");
            }
            Err(e) => {
                mismatches += 1;
                println!("== {name} RE-TRANSFORM-FAIL {e:?}: {written}");
            }
        }
    }
    println!("pass {pass}, transform-refused {transform_refused}, write-refused {write_refused}, mismatches {mismatches}");
}

fn collect<'a>(
    tokens: &'a [Token],
    commands: &mut BTreeMap<String, usize>,
    environments: &mut BTreeMap<String, usize>,
) {
    for token in tokens {
        match token {
            Token::Command { name, args } => {
                *commands.entry(name.clone()).or_default() += 1;
                for arg in args {
                    collect(arg, commands, environments);
                }
            }
            Token::Group(inner) => collect(inner, commands, environments),
            Token::Scripted { nucleus, sub, sup } => {
                collect(std::slice::from_ref(nucleus), commands, environments);
                for part in [sub, sup].into_iter().flatten() {
                    collect(std::slice::from_ref(part), commands, environments);
                }
            }
            Token::Environment { name, rows, .. } => {
                *environments.entry(name.clone()).or_default() += 1;
                for row in rows {
                    for cell in row {
                        collect(cell, commands, environments);
                    }
                }
            }
            Token::Atom(_) => {}
        }
    }
}

fn vocabulary(dir: &Path) {
    let mut commands: BTreeMap<String, usize> = BTreeMap::new();
    let mut environments: BTreeMap<String, usize> = BTreeMap::new();
    let mut refused = 0;
    for (_, source) in sources(dir) {
        let tokens = match parse(&source) {
            Ok(t) => t,
            Err(_) => continue,
        };
        if transform(&tokens).is_ok() {
            continue;
        }
        refused += 1;
        collect(&tokens, &mut commands, &mut environments);
    }
    println!("refused sources: {refused}");
    let mut weighted: Vec<_> = commands.into_iter().collect();
    weighted.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (name, n) in weighted {
        print!("{name}({n}) ");
    }
    println!();
    let mut envs: Vec<_> = environments.into_iter().collect();
    envs.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (name, n) in envs {
        print!("{name}({n}) ");
    }
    println!();
}

fn token_refusers(tokens: &[Token], out: &mut Vec<String>) {
    for token in tokens {
        let name = match token {
            Token::Command { name, args } => {
                for arg in args {
                    token_refusers(arg, out);
                }
                name.clone()
            }
            Token::Group(inner) => {
                token_refusers(inner, out);
                continue;
            }
            Token::Scripted { nucleus, sub, sup } => {
                token_refusers(std::slice::from_ref(nucleus), out);
                for part in [sub, sup].into_iter().flatten() {
                    token_refusers(std::slice::from_ref(part), out);
                }
                continue;
            }
            Token::Environment { name, rows, .. } => {
                for row in rows {
                    for cell in row {
                        token_refusers(cell, out);
                    }
                }
                format!("environment:{name}")
            }
            Token::Atom(_) => continue,
        };
        if transform(std::slice::from_ref(token)).is_err() {
            out.push(name);
        }
    }
}

fn refusers(dir: &Path) {
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    let mut messages: BTreeMap<String, usize> = BTreeMap::new();
    let mut refused = 0;
    for (_, source) in sources(dir) {
        let tokens = match parse(&source) {
            Ok(t) => t,
            Err(_) => continue,
        };
        if let Err(e) = transform(&tokens) {
            refused += 1;
            let message: String = e.message.chars().take(40).collect();
            *messages.entry(message).or_default() += 1;
            let mut found = Vec::new();
            token_refusers(&tokens, &mut found);
            for name in found {
                *names.entry(name).or_default() += 1;
            }
        }
    }
    println!("refused sources: {refused}");
    println!("== messages ==");
    for (m, n) in &messages {
        println!("  {n:3} {m}");
    }
    println!("== per-token refusers ==");
    let mut weighted: Vec<_> = names.into_iter().collect();
    weighted.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (name, n) in weighted {
        println!("  {n:3} {name}");
    }
}

fn operators(f: &Formula, out: &mut BTreeSet<String>) {
    match f {
        Formula::Operator(s) => {
            out.insert(s.clone());
        }
        Formula::Sequence(v) | Formula::Style(v) | Formula::Phantom(v) => {
            v.iter().for_each(|c| operators(c, out))
        }
        Formula::Styled { content, .. } | Formula::Menclose { content, .. } => {
            operators(content, out)
        }
        Formula::Fraction(a, b)
        | Formula::Bevelled(a, b)
        | Formula::Superscript(a, b)
        | Formula::Subscript(a, b)
        | Formula::Under(a, b)
        | Formula::Over(a, b)
        | Formula::Root(a, b) => {
            operators(a, out);
            operators(b, out);
        }
        Formula::SubSup(a, b, c) | Formula::UnderOver(a, b, c) => {
            operators(a, out);
            operators(b, out);
            operators(c, out);
        }
        Formula::Sqrt(a) => operators(a, out),
        Formula::Table(rows, _) => rows.iter().flatten().for_each(|c| operators(c, out)),
        Formula::PaddedBox { content, .. } => content.iter().for_each(|c| operators(c, out)),
        _ => {}
    }
}

fn ops(dir: &Path) {
    for (name, source) in sources(dir) {
        let tokens = match parse(&source) {
            Ok(t) => t,
            Err(_) => continue,
        };
        let formula = match transform(&tokens) {
            Ok(f) => f,
            Err(_) => continue,
        };
        if write(&formula).is_err() {
            let mut set = BTreeSet::new();
            operators(&formula, &mut set);
            println!("{name}: {set:?}");
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_else(|| {
        eprintln!("usage: latex_census <roundtrip|vocabulary|refusers|ops> [dir]");
        std::process::exit(2);
    });
    let dir = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("corpus/reference/katex/derived"));
    let dir = dir.as_path();
    match mode.as_str() {
        "roundtrip" => roundtrip(dir),
        "vocabulary" => vocabulary(dir),
        "refusers" => refusers(dir),
        "ops" => ops(dir),
        other => {
            eprintln!("unknown mode {other:?}");
            std::process::exit(2);
        }
    }
}
