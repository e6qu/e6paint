//! Derive documentation links from the implementation shipped with the editor.
use std::{env, fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rows = std::collections::BTreeMap::new();
    for (file, entries) in [
        (
            "shader.rs",
            &[
                ("noise", "fn noise("),
                ("fbm", "fn fbm("),
                ("flowX flowY dyeA dyeB", "Op::Fluid("),
                ("uv p time progress base input pi", "fn builtin("),
                ("vec3 vec4", "let channels = match"),
            ][..],
        ),
        (
            "script.rs",
            &[
                ("frame loop next", "[\"frame\", n]"),
                ("cue caption locator", "[\"cue\", ms"),
                ("shader", "[\"shader\", target, start"),
                ("camera group object", "[\"camera\"]"),
                ("timer", "[\"timer\", target"),
                ("at after", "[op @ (\"at\""),
                ("wait", "[\"wait\", delay]"),
                ("repeat", "[\"repeat\", n]"),
                ("text", "[\"text\", target"),
                ("color outline mirror grow hide show", "[\"color\", target"),
            ][..],
        ),
        (
            "shader/program.rs",
            &[
                ("vec2f vec3f vec4f", "E::Compose {"),
                ("inputColor", "\"base\" | \"inputColor\""),
                ("dot length", "fun @ (M::Dot"),
            ][..],
        ),
        (
            "shader/library.wgsl",
            &[
                ("rotate2d", "fn rotate2d"),
                ("pulse", "fn pulse"),
                ("cosinePalette", "fn cosinePalette"),
            ][..],
        ),
    ] {
        let path = format!("../editor/src/animation/{file}");
        println!("cargo:rerun-if-changed={path}");
        let content = fs::read_to_string(path)?;
        for (names, needle) in entries {
            let line = content
                .lines()
                .position(|l| l.contains(needle))
                .ok_or_else(|| format!("Missing {needle} in {file}"))?
                + 1;
            for name in names.split_whitespace() {
                rows.insert(name.to_owned(), (file, line));
            }
        }
        if file.ends_with("program.rs") {
            for (i, line) in content.lines().enumerate() {
                if let Some((name, _)) = line
                    .trim()
                    .strip_prefix("M::")
                    .and_then(|s| s.split_once(" =>"))
                {
                    rows.insert(name.to_ascii_lowercase(), (file, i + 1));
                }
            }
        }
    }
    let out =
        PathBuf::from(env::var_os("OUT_DIR").ok_or("Missing OUT_DIR")?).join("builtin_lines.rs");
    let values = rows
        .into_iter()
        .map(|(n, (file, line))| (n, file, line))
        .collect::<Vec<_>>();
    fs::write(
        out,
        format!("const BUILTINS:&[(&str,&str,usize)]=&{values:?};"),
    )?;
    Ok(())
}
