//! Install the same executable from the latest published E6Paint release.

use std::{
    env, fs,
    io::{self, Read, Write},
    path::Path,
    time::Duration,
};

use flate2::read::GzDecoder;
use reqwest::{blocking::Client, redirect::Policy};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const LATEST: &str = "https://api.github.com/repos/e6qu/e6paint/releases/latest";
const MAX_METADATA: u64 = 2 * 1024 * 1024;
const MAX_ARCHIVE: u64 = 128 * 1024 * 1024;
const MAX_EXECUTABLE: u64 = 256 * 1024 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: u64,
    digest: Option<String>,
}

struct Platform {
    os: &'static str,
    arch: &'static str,
    executable_suffix: &'static str,
    archive_suffix: &'static str,
}

impl Platform {
    fn current() -> Result<Self, String> {
        let (os, executable_suffix, archive_suffix) = match env::consts::OS {
            "linux" => ("linux", "", "tar.gz"),
            "macos" => ("macos", "", "tar.gz"),
            "windows" => ("windows", ".exe", "zip"),
            os => return Err(format!("E6Paint releases do not support {os}")),
        };
        let arch = match env::consts::ARCH {
            "x86_64" => "amd64",
            "aarch64" => "arm64",
            arch => return Err(format!("E6Paint releases do not support {arch}")),
        };
        Ok(Self {
            os,
            arch,
            executable_suffix,
            archive_suffix,
        })
    }

    fn asset_name(&self, product: &str, tag: &str) -> String {
        format!(
            "{product}-{tag}-{}-{}.{}",
            self.os, self.arch, self.archive_suffix
        )
    }
}

pub fn run(product: &str, check_only: bool) -> Result<(), String> {
    let message = update(product, check_only)?;
    println!("{message}");
    Ok(())
}

pub fn update(product: &str, check_only: bool) -> Result<String, String> {
    if !matches!(
        product,
        "e6paint-desktop" | "e6paint-server" | "e6paint-cli" | "e6paint-mcp"
    ) {
        return Err("Unknown E6Paint executable for update".into());
    }
    let platform = Platform::current()?;
    let installed = env::current_exe().map_err(|error| error.to_string())?;
    let _lock = if check_only {
        None
    } else {
        Some(lock_installation(&installed)?)
    };
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::limited(5))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .user_agent(concat!("e6paint/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(network_error)?;
    let release = latest_release(&client)?;
    let version = release_version(&release)?;
    let current = Version::parse(crate::VERSION).map_err(|error| error.to_string())?;
    if version <= current {
        return Ok(format!("{product} {current} is up to date"));
    }

    let name = platform.asset_name(product, &release.tag_name);
    let asset = find_asset(&release, &name)?;
    if check_only {
        return Ok(format!(
            "{product} {version} is available (installed {current})"
        ));
    }

    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let archive_path = directory.path().join(&name);
    let executable = format!("{product}{}", platform.executable_suffix);
    let replacement = directory.path().join(&executable);
    download(&client, &release.tag_name, asset, &archive_path)?;
    extract(
        &archive_path,
        &executable,
        &replacement,
        platform.os == "windows",
    )?;
    if product == "e6paint-desktop" {
        let services = installed
            .parent()
            .ok_or("Missing installation directory")?
            .join("services");
        if services.is_symlink() {
            return Err("Expected a regular services directory".into());
        }
        fs::create_dir_all(&services).map_err(|e| e.to_string())?;
        let stage = tempfile::tempdir_in(&services).map_err(|e| e.to_string())?;
        let name = format!("e6paint-server{}", platform.executable_suffix);
        let path = stage.path().join(&name);
        extract(
            &archive_path,
            &format!("services/{name}"),
            &path,
            platform.os == "windows",
        )?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
                .map_err(|e| e.to_string())?;
        }
        fs::rename(path, services.join(name))
            .map_err(|e| format!("Stop the local server before updating. {e}"))?;
    }
    self_replace::self_replace(&replacement)
        .map_err(|error| format!("Could not replace {}: {error}", installed.display()))?;
    Ok(format!("Updated {product} from {current} to {version}"))
}

/// Startup notices use a short timeout and never fetch an archive.
pub fn available(product: &str) -> Result<Option<String>, String> {
    let client = Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(3))
        .user_agent(concat!("e6paint/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(network_error)?;
    let release = latest_release(&client)?;
    let version = release_version(&release)?;
    if version <= Version::parse(crate::VERSION).map_err(|e| e.to_string())? {
        return Ok(None);
    }
    find_asset(
        &release,
        &Platform::current()?.asset_name(product, &release.tag_name),
    )?;
    Ok(Some(version.to_string()))
}

fn lock_installation(installed: &Path) -> Result<fs::File, String> {
    let directory = installed
        .parent()
        .ok_or("Could not locate the E6Paint installation")?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(directory.join(".e6paint-update.lock"))
        .map_err(|error| {
            format!(
                "Cannot update the installation in {}: {error}",
                directory.display()
            )
        })?;
    lock.try_lock()
        .map_err(|error| format!("Cannot lock the E6Paint installation for update: {error}"))?;
    Ok(lock)
}

fn latest_release(client: &Client) -> Result<Release, String> {
    let response = client
        .get(LATEST)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .header("Cache-Control", "no-cache")
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(network_error)?;
    let mut bytes = Vec::new();
    response
        .take(MAX_METADATA + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_METADATA {
        return Err("GitHub release metadata exceeded its size limit".into());
    }
    serde_json::from_slice(&bytes)
        .map_err(|error| format!("Invalid GitHub release metadata: {error}"))
}

fn release_version(release: &Release) -> Result<Version, String> {
    let tag = release
        .tag_name
        .strip_prefix('v')
        .ok_or("Expected a v-prefixed release tag")?;
    let version = Version::parse(tag).map_err(|error| format!("Invalid release tag: {error}"))?;
    if release.draft || release.prerelease || !version.pre.is_empty() || !version.build.is_empty() {
        return Err("Expected a stable published GitHub release".into());
    }
    Ok(version)
}

fn find_asset<'a>(release: &'a Release, name: &str) -> Result<&'a Asset, String> {
    let mut matches = release.assets.iter().filter(|asset| asset.name == name);
    let asset = matches
        .next()
        .ok_or_else(|| format!("Release archive {name} is missing"))?;
    if matches.next().is_some()
        || asset.state != "uploaded"
        || !(1..=MAX_ARCHIVE).contains(&asset.size)
    {
        return Err(format!("Invalid or incomplete release archive {name}"));
    }
    if asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .is_none_or(|hex| hex.len() != 64 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Err(format!(
            "Release archive {name} has no valid SHA-256 digest"
        ));
    }
    Ok(asset)
}

fn archive_digest(digest: Sha256) -> String {
    format!("sha256:{}", hex::encode(digest.finalize()))
}

fn download(client: &Client, tag: &str, asset: &Asset, path: &Path) -> Result<(), String> {
    let url = format!(
        "{}/releases/download/{tag}/{}",
        env!("CARGO_PKG_REPOSITORY"),
        asset.name
    );
    let mut response = client
        .get(url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(network_error)?
        .take(asset.size + 1);
    let result = (|| -> io::Result<(u64, String)> {
        let mut archive = fs::File::create(path)?;
        let mut digest = Sha256::new();
        let mut bytes = [0; 32 * 1024];
        let mut size = 0;
        loop {
            let count = response.read(&mut bytes)?;
            if count == 0 {
                break;
            }
            archive.write_all(&bytes[..count])?;
            digest.update(&bytes[..count]);
            size += count as u64;
        }
        Ok((size, archive_digest(digest)))
    })()
    .map_err(|error| format!("Could not download {}: {error}", asset.name))?;
    if result.0 != asset.size || asset.digest.as_deref() != Some(&result.1) {
        return Err(format!("SHA-256 or size mismatch for {}", asset.name));
    }
    Ok(())
}

fn extract(archive: &Path, executable: &str, replacement: &Path, zip: bool) -> Result<(), String> {
    let file = fs::File::open(archive).map_err(|error| error.to_string())?;
    let result = if zip {
        extract_zip(file, executable, replacement)
    } else {
        extract_tar(file, executable, replacement)
    };
    result.map_err(|error| format!("Could not extract {executable}: {error}"))
}

fn extract_zip(file: fs::File, executable: &str, replacement: &Path) -> io::Result<()> {
    let mut zip = zip::ZipArchive::new(file)?;
    let mut found = false;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        if entry.name()? == executable {
            if found || !entry.is_file() || entry.is_symlink() {
                return Err(io::Error::other("Expected exactly one regular executable"));
            }
            copy_executable(entry.size(), &mut entry, replacement)?;
            found = true;
        }
    }
    if !found {
        return Err(io::Error::other("Executable missing from archive"));
    }
    Ok(())
}

fn extract_tar(file: fs::File, executable: &str, replacement: &Path) -> io::Result<()> {
    let mut tar = tar::Archive::new(GzDecoder::new(file).take(MAX_EXECUTABLE * 2));
    let mut found = false;
    for entry in tar.entries()? {
        let mut entry = entry?;
        if entry.path_bytes() == executable.as_bytes() {
            if found || !entry.header().entry_type().is_file() {
                return Err(io::Error::other("Expected exactly one regular executable"));
            }
            copy_executable(entry.size(), &mut entry, replacement)?;
            found = true;
        }
    }
    if !found {
        return Err(io::Error::other("Executable missing from archive"));
    }
    Ok(())
}

fn copy_executable(size: u64, entry: &mut impl Read, path: &Path) -> io::Result<()> {
    if !(1..=MAX_EXECUTABLE).contains(&size) {
        return Err(io::Error::other(
            "Executable exceeds the size limit or is empty",
        ));
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    if io::copy(&mut entry.take(size + 1), &mut file)? != size {
        return Err(io::Error::other(
            "Executable size does not match the archive",
        ));
    }
    file.sync_all()
}

fn network_error(error: reqwest::Error) -> String {
    format!("GitHub release request failed: {}", error.without_url())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_only_a_complete_stable_platform_archive() -> Result<(), String> {
        let digest = archive_digest(Sha256::new_with_prefix(b"archive bytes"));
        assert_eq!(
            digest,
            "sha256:cc9c340301ad4ba5e54aa24b442ff938d1ed84f7f32c4c5a73773c58af37bd1b"
        );
        let release: Release = serde_json::from_value(serde_json::json!({
            "tag_name": "v1.10.0",
            "draft": false,
            "prerelease": false,
            "assets": [{
                "name": "e6paint-mcp-v1.10.0-linux-arm64.tar.gz",
                "state": "uploaded",
                "size": 3072,
                "digest": digest
            }]
        }))
        .map_err(|error| error.to_string())?;
        let platform = Platform {
            os: "linux",
            arch: "arm64",
            executable_suffix: "",
            archive_suffix: "tar.gz",
        };
        let version = release_version(&release)?;
        assert!(version > Version::new(1, 2, 0));
        assert_eq!(
            find_asset(
                &release,
                &platform.asset_name("e6paint-mcp", &release.tag_name)
            )?
            .size,
            3072
        );
        assert!(
            find_asset(
                &release,
                &platform.asset_name("e6paint-cli", &release.tag_name)
            )
            .is_err()
        );
        assert!(
            release_version(&Release {
                prerelease: true,
                ..release
            })
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn extracts_the_named_executable_from_a_release_archive()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let archive = directory.path().join("release.tar.gz");
        let binary = directory.path().join("staged");
        let contents = b"example executable bytes";
        let mut writer = tar::Builder::new(flate2::write::GzEncoder::new(
            fs::File::create(&archive)?,
            flate2::Compression::default(),
        ));
        let mut header = tar::Header::new_gnu();
        header.set_size(contents.len() as u64);
        header.set_mode(0o755);
        writer.append_data(&mut header, "e6paint-cli", &contents[..])?;
        writer.into_inner()?.finish()?;
        extract(&archive, "e6paint-cli", &binary, false)?;
        assert_eq!(fs::read(binary)?, contents);
        let missing = directory.path().join("missing");
        assert!(extract(&archive, "e6paint-server", &missing, false).is_err());
        assert!(!missing.exists());
        Ok(())
    }
}
