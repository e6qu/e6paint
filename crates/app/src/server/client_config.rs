//! Per-user instance settings for native automation clients.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use url::Url;

const DEFAULT_INSTANCE: &str = "desktop";
const MAX_CONFIG_BYTES: u64 = 64 * 1024;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Desktop,
    Server,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OAuth {
    pub issuer: String,
    pub client_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback_port: Option<u16>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Instance {
    kind: Kind,
    url: String,
    #[serde(default, alias = "oauth", skip_serializing_if = "Option::is_none")]
    shauth: Option<OAuth>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    default_instance: String,
    instances: std::collections::BTreeMap<String, Instance>,
}

#[derive(Clone)]
pub(super) struct Target {
    pub name: String,
    pub origin: Url,
    pub managed_token: Option<String>,
    pub shauth: Option<OAuth>,
}

impl Target {
    pub fn public() -> Result<Self, String> {
        Self::from_instance(
            "public",
            Instance {
                kind: Kind::Server,
                url: "https://paint.dev.e6qu.dev".into(),
                shauth: Some(OAuth {
                    issuer: "https://auth.dev.e6qu.dev".into(),
                    client_id: "e6paint-cli".into(),
                    callback_port: Some(17652),
                }),
            },
        )
    }

    pub fn local() -> Result<Self, String> {
        Self::from_instance(DEFAULT_INSTANCE, default_instance()?)
    }

    pub fn resolve(name: Option<&str>) -> Result<Self, String> {
        let path = path()?;
        let Some(config) = load(&path)? else {
            return match name {
                None | Some(DEFAULT_INSTANCE) => Self::local(),
                Some(name) => Err(format!(
                    "Unknown E6Paint instance {name:?}. Create {} with config init.",
                    path.display()
                )),
            };
        };
        let name = name.unwrap_or(&config.default_instance);
        let instance =
            config.instances.get(name).cloned().ok_or_else(|| {
                format!("Unknown E6Paint instance {name:?} in {}", path.display())
            })?;
        Self::from_instance(name, instance)
    }

    fn from_instance(name: &str, instance: Instance) -> Result<Self, String> {
        let origin = parse_origin(&instance.url)?;
        if matches!(instance.kind, Kind::Desktop)
            && (!loopback(&origin) || instance.shauth.is_some())
        {
            return Err(
                "A desktop instance must use a loopback URL and local authentication".into(),
            );
        }
        if instance.shauth.is_some() && origin.scheme() != "https" && !loopback(&origin) {
            return Err("A server using OAuth must use HTTPS".into());
        }
        if let Some(auth) = &instance.shauth {
            parse_issuer(&auth.issuer)?;
            if auth.client_id.is_empty()
                || auth.client_id.len() > 255
                || auth.callback_port == Some(0)
            {
                return Err("Invalid OAuth client ID or callback port".into());
            }
        }
        Ok(Self {
            name: name.into(),
            origin,
            managed_token: None,
            shauth: instance.shauth,
        })
    }
}

pub(super) fn path() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("E6PAINT_CONFIG_FILE") {
        let path = PathBuf::from(path);
        if !path.is_absolute() {
            return Err("E6PAINT_CONFIG_FILE must be an absolute path".into());
        }
        return Ok(path);
    }
    dirs::config_dir()
        .map(|directory| directory.join("e6paint").join("config.toml"))
        .ok_or_else(|| "Could not locate the per-user E6Paint configuration directory".into())
}

pub(super) fn init() -> Result<PathBuf, String> {
    let path = path()?;
    let directory = path
        .parent()
        .ok_or("Missing E6Paint configuration directory")?;
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let config = Config {
        default_instance: DEFAULT_INSTANCE.into(),
        instances: [(DEFAULT_INSTANCE.into(), default_instance()?)].into(),
    };
    let data = toml::to_string_pretty(&config).map_err(|error| error.to_string())?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(directory).map_err(|error| error.to_string())?;
    temporary
        .write_all(data.as_bytes())
        .map_err(|error| error.to_string())?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|error| error.to_string())?;
    temporary
        .persist_noclobber(&path)
        .map_err(|error| format!("Could not create {}: {}", path.display(), error.error))?;
    Ok(path)
}

pub(super) fn servers() -> Result<Vec<Target>, String> {
    let mut list = vec![Target::public()?];
    if let Some(config) = load(&path()?)? {
        for (name, instance) in config.instances {
            if matches!(instance.kind, Kind::Server) {
                list.push(Target::from_instance(&name, instance)?);
            }
        }
    }
    Ok(list)
}

pub(super) fn add_server(name: &str, url: &str, shauth: Option<OAuth>) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty()
        || name == "public"
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err("Choose a unique server name using letters, numbers, - or _".into());
    }
    let instance = Instance {
        kind: Kind::Server,
        url: url.trim().into(),
        shauth,
    };
    let target = Target::from_instance(name, instance.clone())?;
    if !loopback(&target.origin) && target.shauth.is_none() {
        return Err("Remote sync requires OAuth".into());
    }
    let path = path()?;
    let mut config = match load(&path)? {
        Some(config) => config,
        None => {
            init()?;
            load(&path)?.ok_or("Missing server configuration")?
        }
    };
    if config.instances.contains_key(name) {
        return Err("Server name already exists".into());
    }
    config.instances.insert(name.into(), instance);
    let data = toml::to_string_pretty(&config).map_err(|e| e.to_string())?;
    if data.len() as u64 > MAX_CONFIG_BYTES {
        return Err("Server configuration exceeds size limit".into());
    }
    let mut file =
        tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing settings directory")?)
            .map_err(|e| e.to_string())?;
    file.write_all(data.as_bytes())
        .and_then(|()| file.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}

fn default_instance() -> Result<Instance, String> {
    Ok(Instance {
        kind: Kind::Desktop,
        url: format!("http://127.0.0.1:{}", super::port()?),
        shauth: None,
    })
}

fn load(path: &Path) -> Result<Option<Config>, String> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
    };
    let mut text = String::new();
    file.take(MAX_CONFIG_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|error| format!("Could not read {}: {error}", path.display()))?;
    if text.len() as u64 > MAX_CONFIG_BYTES {
        return Err(format!(
            "{} exceeds the configuration size limit",
            path.display()
        ));
    }
    toml::from_str(&text)
        .map(Some)
        .map_err(|error| format!("Invalid E6Paint configuration {}: {error}", path.display()))
}

pub(super) fn loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        Some(url::Host::Domain("localhost")) => true,
        _ => false,
    }
}

pub(super) fn parse_origin(value: &str) -> Result<Url, String> {
    let url = parse_issuer(value)?;
    if url.path() != "/" {
        return Err("Expected an origin without a path".into());
    }
    Ok(url)
}

pub(super) fn parse_issuer(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|error| format!("Invalid instance origin: {error}"))?;
    if url.host().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !(url.scheme() == "https" || url.scheme() == "http" && loopback(&url))
    {
        return Err("Expected an HTTPS origin or a loopback HTTP origin".into());
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_origins_accept_https_and_loopback_http() -> Result<(), String> {
        assert!(loopback(&parse_origin("http://127.0.0.1:7456")?));
        assert!(loopback(&parse_origin("http://[::1]:7456")?));
        assert!(parse_origin("https://paint.example.invalid").is_ok());
        assert!(parse_origin("https://user@paint.example.invalid").is_err());
        assert!(parse_origin("https://paint.example.invalid/other").is_err());
        assert!(parse_origin("http://paint.example.invalid").is_err());
        Ok(())
    }
}
