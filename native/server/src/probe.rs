//! Standalone HTTP checks for the packaged server and image.
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};

use axum::{
    body::{to_bytes, Body},
    http::{header, Method, Request, StatusCode},
};
use hyper_util::rt::TokioIo;
use tokio::{net::TcpStream, time::timeout};

use crate::{cli::Options, Result};

async fn fetch(address: SocketAddr, method: Method, path: &str) -> Result<String> {
    timeout(Duration::from_secs(3), async {
        let socket = TcpStream::connect(address).await?;
        let (mut client, connection) =
            hyper::client::conn::http1::handshake(TokioIo::new(socket)).await?;
        tokio::spawn(connection);
        let request = Request::builder()
            .method(method.clone())
            .uri(path)
            .header(header::HOST, address.to_string())
            .header(header::CONNECTION, "close")
            .body(Body::empty())?;
        let response = client.send_request(request).await?;
        if response.status() != StatusCode::OK {
            return Err(format!("{path} returned {}", response.status()).into());
        }
        if method == Method::HEAD {
            let mime = if path.ends_with(".wasm") {
                "application/wasm"
            } else {
                "application/zip"
            };
            if response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                != Some(mime)
                || response
                    .headers()
                    .get(header::CONTENT_LENGTH)
                    .and_then(|v| v.to_str().ok()?.parse::<u64>().ok())
                    .unwrap_or_default()
                    < 22
            {
                return Err(format!("Missing or invalid artifact at {path}").into());
            }
            return Ok(String::new());
        }
        let data = to_bytes(Body::new(response.into_body()), 8 * 1024 * 1024).await?;
        Ok(String::from_utf8(data.to_vec())?)
    })
    .await?
}

pub async fn health(mut address: SocketAddr, revision: &str) -> Result<()> {
    if address.ip().is_unspecified() {
        address.set_ip(if address.is_ipv4() {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        } else {
            IpAddr::V6(Ipv6Addr::LOCALHOST)
        });
    }
    let body = fetch(address, Method::GET, "/health").await?;
    let data: serde_json::Value = serde_json::from_str(&body)?;
    if data["service"] != "tora" || data["revision"] != revision {
        return Err("Unexpected service or revision at /health".into());
    }
    Ok(())
}

pub async fn check(address: SocketAddr, options: &Options) -> Result<()> {
    health(address, &options.revision).await?;
    let website = options.root.join(".tora-site").is_file();
    let prefix = if website { "/docs" } else { "" };
    if website {
        for lang in ["/", "/en/", "/ja/"] {
            for page in ["", "showcase/", "releases/"] {
                let route = format!("{lang}{page}");
                let body = fetch(address, Method::GET, &route).await?;
                if !body.contains("hreflang=\"x-default\"")
                    || !body.contains(&format!("href=\"/docs{lang}\""))
                    || !body.contains("href=\"/studio/\"")
                {
                    return Err(format!("Missing site navigation or metadata at {route}").into());
                }
            }
        }
    }
    for route in [
        "/",
        "/en/",
        "/ja/",
        "/projects/",
        "/create/",
        "/choices/",
        "/diagrams/",
        "/publish/",
    ] {
        let body = fetch(address, Method::GET, &format!("{prefix}{route}")).await?;
        if ![
            "kd-content",
            "application/ld+json",
            "hreflang=\"x-default\"",
        ]
        .iter()
        .all(|s| body.contains(s))
        {
            return Err(format!("Missing documentation metadata at {route}").into());
        }
    }
    let sitemap = fetch(address, Method::GET, "/sitemap.xml").await?;
    let guide_base = if sitemap.contains("<loc>https://tora.kiba.red/docs/</loc>") {
        "https://tora.kiba.red/docs/"
    } else {
        "https://tora.kiba.red/"
    };
    if !sitemap.contains("<xhtml:link")
        || !fetch(address, Method::GET, "/llms.txt")
            .await?
            .contains(&format!("{guide_base}ja/"))
        || website && !sitemap.contains("<loc>https://tora.kiba.red/showcase/</loc>")
    {
        return Err("Missing discovery data for the website or guide".into());
    }
    // A standalone guide built for a subpath does not own the host's robots.txt.
    if (website || guide_base == "https://tora.kiba.red/")
        && !fetch(address, Method::GET, "/robots.txt")
            .await?
            .contains("Sitemap: https://tora.kiba.red/sitemap.xml")
    {
        return Err("Missing sitemap in /robots.txt".into());
    }
    if options.studio.is_some() {
        fetch(address, Method::HEAD, "/studio/studio.wasm").await?;
        let body = fetch(address, Method::GET, "/studio/").await?;
        if !body.contains("studio-engine.js") || body.contains("__EDITOR_KEY__") {
            return Err("Missing browser editor at /studio/".into());
        }
        for asset in [
            "studio-engine.js",
            "studio-worker.js",
            "studio.js",
            "editor.js",
        ] {
            if fetch(address, Method::GET, &format!("/studio/{asset}"))
                .await?
                .is_empty()
            {
                return Err(format!("Empty editor asset {asset}").into());
            }
        }
    }
    if options.downloads.is_some() {
        let page = fetch(address, Method::GET, "/downloads/").await?;
        if page.contains("downloads.js") {
            fetch(address, Method::GET, "/downloads/downloads.js").await?;
        }
        let manifest = fetch(address, Method::GET, "/downloads/SHA256SUMS.txt").await?;
        if manifest.trim().is_empty() {
            return Err("Empty downloads manifest".into());
        }
        for line in manifest.lines() {
            let (checksum, name) = line.split_once("  ").ok_or("Invalid SHA256SUMS.txt")?;
            if checksum.len() != 64
                || !checksum.bytes().all(|b| b.is_ascii_hexdigit())
                || !name.ends_with(".zip")
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
                || !page.contains(name)
            {
                return Err("Invalid or unlisted release in SHA256SUMS.txt".into());
            }
            fetch(address, Method::HEAD, &format!("/downloads/{name}")).await?;
        }
    }
    println!("Tora image probe passed ({})", options.revision);
    Ok(())
}
