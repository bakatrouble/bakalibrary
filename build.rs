//! Build-time OpenAPI document.
//!
//! `cargo build` regenerates `src/docs/openapi.yaml` from the `@openapi` and
//! `@route` annotations in the root `src` tree and the API crate, so the
//! served document and the generated web client never go stale. The generated
//! directory is excluded from the scan inputs: oas-forge only excludes its own
//! output, and the committed YAML would otherwise be read back as a root.

use std::path::{Path, PathBuf};

use oas_forge::{Generator, OutputKind};

/// The maximal scan subtrees of `src`, excluding `excluded` (the generated
/// docs folder).
fn scan_inputs(src: &Path, excluded: &Path) -> Vec<PathBuf> {
    fn expand(dir: &Path, excluded: &Path, out: &mut Vec<PathBuf>) {
        if dir == excluded {
            return;
        }
        if excluded.starts_with(dir) {
            let mut children: Vec<PathBuf> = Vec::new();
            let entries = std::fs::read_dir(dir).unwrap_or_else(|error| {
                eprintln!("docs scan failed: cannot read {}: {error}", dir.display());
                std::process::exit(1);
            });
            for entry in entries.filter_map(Result::ok) {
                children.push(entry.path());
            }
            children.sort();
            for child in children {
                if child.is_dir() {
                    expand(&child, excluded, out);
                } else {
                    out.push(child);
                }
            }
        } else {
            out.push(dir.to_path_buf());
        }
    }

    let mut inputs = Vec::new();
    expand(src, excluded, &mut inputs);
    inputs
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let docs = root.join("src/docs");
    let mut inputs = scan_inputs(&root.join("src"), &docs);
    // The API crate carries the route blocks; schema types travel with the
    // operations that reference them.
    inputs.extend(scan_inputs(&root.join("crates/api/src"), &docs));
    if let Err(error) = std::fs::create_dir_all(&docs) {
        eprintln!(
            "docs scan failed: cannot create {}: {error}",
            docs.display()
        );
        std::process::exit(1);
    }
    let mut generator = Generator::new().scope("http");
    for input in &inputs {
        generator = generator.input(input);
    }
    if let Err(error) = generator
        .output_as(OutputKind::Full, docs.join("openapi.yaml"))
        .emit_cargo_directives(true)
        .generate()
    {
        eprintln!("OpenAPI generation failed: {error:?}");
        std::process::exit(1);
    }
}
