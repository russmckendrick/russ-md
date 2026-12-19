//! Renders the six sample diagrams to SVG files, without GPUI, and reports what rendered,
//! how long it took and which colours ended up in the output.
//!
//! Usage: render [matrix | <route>]   where route is plain, mermaid, or native-<edge>-<marker>

use std::{collections::BTreeSet, fs, path::PathBuf, time::Instant};

use spike_diagrams::{
    DIAGRAMS, DRACULA, PAPER_DARK, PAPER_LIGHT, PROBES, Route, Tokens, mermaid_config, render,
    selection,
};

const FONT: &str = "Helvetica Neue";

fn colours(svg: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let bytes = svg.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let end = (i + 1..bytes.len())
                .find(|j| !bytes[*j].is_ascii_hexdigit())
                .unwrap_or(bytes.len());
            let len = end - i - 1;
            if (len == 3 || len == 6 || len == 8)
                && i > 0
                && matches!(bytes[i - 1], b'"' | b':' | b' ' | b'\'')
            {
                found.insert(svg[i..end].to_ascii_lowercase());
            }
            i = end;
        } else {
            i += 1;
        }
    }
    found
}

fn route(name: &str, tokens: &Tokens) -> Result<Route, String> {
    match name {
        "plain" => Ok(Route::Plain),
        "mermaid" => Ok(Route::Mermaid(mermaid_config(tokens, FONT))),
        other => {
            let mut parts = other.split('-').skip(1);
            let edge = parts.next().unwrap_or("curved");
            let marker = parts.next().unwrap_or("filled");
            selection(tokens, FONT, edge, marker).map(Route::Native)
        }
    }
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_else(|| "matrix".into());
    let out = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/spike-diagrams");

    if arg == "matrix" {
        // Which theming routes get which diagram families through the compact profile?
        for name in [
            "plain",
            "mermaid",
            "native-curved-filled",
            "native-straight-filled",
            "native-orthogonal-filled",
            "native-straight-classic",
        ] {
            let route = match route(name, &PAPER_LIGHT) {
                Ok(route) => route,
                Err(error) => {
                    println!("{name:26} {error}");
                    continue;
                }
            };
            for defaults in [false, true] {
                let cells: Vec<String> = DIAGRAMS
                    .iter()
                    .map(|(diagram, source)| {
                        let auto = render(source, &route, "m", defaults, false);
                        let compact = render(source, &route, "m", defaults, true);
                        let html = auto
                            .as_ref()
                            .map_or(0, |svg| svg.matches("<foreignObject").count());
                        format!(
                            "{diagram}={}{}/{}",
                            if auto.is_ok() { "ok" } else { "no" },
                            if html > 0 { "(html)" } else { "" },
                            if compact.is_ok() { "ok" } else { "no" }
                        )
                    })
                    .collect();
                println!(
                    "{name:26} defaults={defaults:5} (auto/compact) {}",
                    cells.join("  ")
                );
                for (diagram, source) in DIAGRAMS {
                    if let Err(error) = render(source, &route, "m", defaults, false) {
                        println!("{:26}   auto {diagram}: {error}", "");
                    }
                    if defaults && let Err(error) = render(source, &route, "m", defaults, true) {
                        println!("{:26}   compact {diagram}: {error}", "");
                    }
                }
            }
        }
        return;
    }

    if arg == "docs" {
        // Every mermaid block in the given markdown files: the project's own diagrams.
        let route = match route("native-curved-filled", &PAPER_LIGHT) {
            Ok(route) => route,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        };
        let (mut total, mut compact, mut other, mut failed) = (0, 0, 0, 0);
        for path in std::env::args().skip(2) {
            let Ok(text) = fs::read_to_string(&path) else {
                eprintln!("could not read {path}");
                continue;
            };
            // A fence inside a list item is indented, and so is its closing line.
            let mut blocks: Vec<String> = Vec::new();
            let mut open: Option<String> = None;
            for line in text.lines() {
                match &mut open {
                    None if line.trim() == "```mermaid" => open = Some(String::new()),
                    None => {}
                    Some(block) if line.trim() == "```" => {
                        blocks.push(std::mem::take(block));
                        open = None;
                    }
                    Some(block) => {
                        block.push_str(line);
                        block.push('\n');
                    }
                }
            }
            for (index, source) in blocks.iter().enumerate() {
                let kind = source.lines().next().unwrap_or_default().trim();
                total += 1;
                if render(source, &route, "d", true, true).is_ok() {
                    compact += 1;
                    println!("compact  {path} #{index} {kind}");
                } else {
                    match render(source, &route, "d", true, false) {
                        Ok(_) => {
                            other += 1;
                            println!("parity   {path} #{index} {kind}");
                        }
                        Err(error) => {
                            failed += 1;
                            println!("FAILED   {path} #{index} {kind}: {error}");
                        }
                    }
                }
            }
        }
        println!(
            "{total} blocks: {compact} compact, {other} through the other emitter, {failed} failed"
        );
        return;
    }

    if arg == "probe" {
        let name = std::env::args()
            .nth(2)
            .unwrap_or_else(|| "native-curved-filled".into());
        let route = match route(&name, &PAPER_LIGHT) {
            Ok(route) => route,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        };
        let dir = out.join("probe");
        let _ = fs::create_dir_all(&dir);
        let mut passed = 0;
        for (index, (label, source)) in PROBES.iter().enumerate() {
            match render(source, &route, &format!("probe-{index}"), true, true) {
                Ok(svg) => {
                    passed += 1;
                    println!("ok   {label}");
                    let _ = fs::write(dir.join(format!("{index:02}.svg")), svg);
                }
                Err(error) => {
                    match render(source, &route, &format!("probe-{index}"), true, false) {
                        Ok(svg) => {
                            println!(
                                "FALLBACK {label}: compact said `{}`; other emitter gave {} bytes, foreignObject={}, <style>={}",
                                error.rsplit(": ").next().unwrap_or_default(),
                                svg.len(),
                                svg.matches("<foreignObject").count(),
                                svg.matches("<style").count()
                            );
                            let _ = fs::write(dir.join(format!("{index:02}-fallback.svg")), svg);
                        }
                        Err(_) => println!("NO   {label}: {error}"),
                    }
                }
            }
        }
        println!(
            "{passed} of {} constructs rendered in the compact profile",
            PROBES.len()
        );
        return;
    }

    for tokens in [PAPER_LIGHT, PAPER_DARK, DRACULA] {
        let dir = out.join(&arg).join(tokens.name);
        if let Err(error) = fs::create_dir_all(&dir) {
            eprintln!("could not create {}: {error}", dir.display());
            return;
        }
        let t0 = Instant::now();
        let route = match route(&arg, &tokens) {
            Ok(route) => route,
            Err(error) => {
                eprintln!("{error}");
                return;
            }
        };
        println!(
            "== {} via {arg} (theme ready in {:?})",
            tokens.name,
            t0.elapsed()
        );
        let mut all = BTreeSet::new();
        for (name, source) in DIAGRAMS {
            let t0 = Instant::now();
            match render(
                source,
                &route,
                &format!("{}-{name}", tokens.name),
                true,
                true,
            ) {
                Ok(svg) => {
                    let took = t0.elapsed();
                    let found = colours(&svg);
                    println!(
                        "{name:10} ok  {took:>10.2?}  {:>6} bytes  foreignObject={}  <text>={}  <style>={}  colours={}",
                        svg.len(),
                        svg.matches("<foreignObject").count(),
                        svg.matches("<text").count(),
                        svg.matches("<style").count(),
                        found.len()
                    );
                    all.extend(found);
                    let _ = fs::write(dir.join(format!("{name}.svg")), svg);
                }
                Err(error) => println!("{name:10} FAILED: {error}"),
            }
        }
        println!(
            "colours used across all six: {}",
            all.into_iter().collect::<Vec<_>>().join(" ")
        );
    }
    match render(
        "flowchart TD\n    a[\"unclosed --> b\n",
        &Route::Plain,
        "broken",
        true,
        true,
    ) {
        Ok(_) => println!("broken source: rendered anyway"),
        Err(error) => println!("broken source: error: {error}"),
    }
}
