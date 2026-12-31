//! Native HTTP transport for the desktop and each configured E6Paint server.

use std::{io::Read, time::Duration};

use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    redirect::Policy,
};
use serde_json::Value;
use url::Url;

use super::{
    BoardCommand, TIMEOUT, client_auth,
    client_config::{Target, loopback},
};

pub(super) fn transport(origin: &Url) -> Result<Client, String> {
    let client = Client::builder()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(TIMEOUT)
        .user_agent(concat!("e6paint/", env!("CARGO_PKG_VERSION")));
    let client = if loopback(origin) {
        client.no_proxy()
    } else {
        client.https_only(true)
    };
    client
        .build()
        .map_err(|error| error.without_url().to_string())
}

pub(super) fn call(target: &Target, input: Value) -> Result<Value, String> {
    send(target, input, false)
}
pub(super) fn send(target: &Target, input: Value, stdio: bool) -> Result<Value, String> {
    let command: BoardCommand = serde_json::from_value(input).map_err(|error| error.to_string())?;
    let (path, authorization) = match &target.shauth {
        Some(config) => (
            "/api/v1/account/command",
            Some(format!(
                "Bearer {}",
                client_auth::access_token(target, config)?
            )),
        ),
        None if let Some(token) = &target.managed_token
            && loopback(&target.origin) =>
        {
            ("/api/v1/command", Some(format!("Bearer {token}")))
        }
        None => ("/api/v1/command", super::token()?),
    };
    let url = target
        .origin
        .join(path)
        .map_err(|error| error.to_string())?;
    let builder = transport(&target.origin)?.post(url).json(&command);
    let builder = if stdio {
        builder.header("x-e6paint-client", "mcp-stdio")
    } else {
        builder
    };
    let request = match authorization {
        Some(value) => builder.header(reqwest::header::AUTHORIZATION, value),
        None => builder,
    };
    let response = request
        .send()
        .map_err(|error| format!("Could not reach {}: {}", target.name, error.without_url()))?;
    parse_response(target, response)
}

pub(super) fn verify_session(target: &Target, access: &str) -> Result<(), String> {
    let url = target
        .origin
        .join("/api/v1/account/session")
        .map_err(|error| error.to_string())?;
    let response = transport(&target.origin)?
        .get(url)
        .bearer_auth(access)
        .send()
        .map_err(|error| {
            format!(
                "Could not verify the OAuth login with {}: {}",
                target.name,
                error.without_url()
            )
        })?;
    let body = parse_response(target, response)?;
    if body
        .get("subject")
        .and_then(Value::as_str)
        .is_none_or(str::is_empty)
    {
        return Err("The E6Paint server did not confirm the OAuth account".into());
    }
    Ok(())
}

fn parse_response(target: &Target, response: Response) -> Result<Value, String> {
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED && target.shauth.is_some() {
        return Err(format!(
            "{} rejected the OAuth login. Run e6paint-cli login for this instance.",
            target.name
        ));
    }
    if status == StatusCode::OK {
        return serde_json::from_reader(response)
            .map_err(|error| format!("Invalid response from {}: {error}", target.name));
    }
    let mut body = Vec::new();
    response
        .take(64 * 1024)
        .read_to_end(&mut body)
        .map_err(|error| format!("Could not read the error from {}: {error}", target.name))?;
    let detail = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|json| json["error"].as_str().map(str::to_owned));
    Err(match detail {
        Some(detail) => format!("{} returned {status}: {detail}", target.name),
        None => format!("{} returned {status}", target.name),
    })
}
