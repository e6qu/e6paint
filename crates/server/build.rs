use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-env-changed=E6PAINT_WEB_DIST");
    let mut assets = String::from("&[\n");
    if let Some(directory) = env::var_os("E6PAINT_WEB_DIST") {
        let directory = PathBuf::from(directory).canonicalize()?;
        println!("cargo:rerun-if-changed={}", directory.display());
        collect(&directory, &directory, &mut assets)?;
    }
    assets.push_str("]\n");
    let output = env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("Missing OUT_DIR"))?;
    fs::write(PathBuf::from(output).join("assets.rs"), assets)
}

fn collect(root: &Path, directory: &Path, assets: &mut String) -> io::Result<()> {
    use std::fmt::Write as _;

    let mut entries = fs::read_dir(directory)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            collect(root, &path, assets)?;
        } else if file_type.is_file() {
            let name = path
                .strip_prefix(root)
                .map_err(io::Error::other)?
                .to_str()
                .ok_or_else(|| io::Error::other("Web asset names must be UTF-8"))?
                .replace(std::path::MAIN_SEPARATOR, "/");
            let file = path
                .to_str()
                .ok_or_else(|| io::Error::other("Web asset paths must be UTF-8"))?;
            writeln!(assets, "({name:?}, include_bytes!({file:?})),").map_err(io::Error::other)?;
        } else {
            return Err(io::Error::other(format!(
                "Unexpected file type for web asset {}",
                path.display()
            )));
        }
    }
    Ok(())
}
