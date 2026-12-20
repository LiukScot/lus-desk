//! The name and the logo a page declares, to fill in a new bookmark.

use std::time::Duration;

use reqwest::header::CONTENT_TYPE;
use reqwest::{Client, Response};
use serde::Serialize;
use url::Url;

/// The title and the logo are in the first lines of a page.
const READ: usize = 512 * 1024;
const TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Proposal {
    name: Option<String>,
    icon: Option<Url>,
}

/// What can't be found stays empty: the visitor writes it.
pub async fn propose(http: &Client, link: Url) -> Proposal {
    let Some(answer) = open(http, link).await else {
        return Proposal::default();
    };
    let address = answer.url().clone();
    // The title of an error is not the name of the page.
    let mut proposal = match answer.status().is_success() {
        true => find(&text(answer).await, &address),
        false => Proposal::default(),
    };
    if proposal.icon.is_none() {
        proposal.icon = usual_logo(http, &address).await;
    }
    proposal
}

async fn open(http: &Client, link: Url) -> Option<Response> {
    let answer = http.get(link).timeout(TIMEOUT).send().await;
    answer
        .inspect_err(|error| tracing::debug!(%error, "[developer] A new bookmark did not answer"))
        .ok()
}

async fn usual_logo(http: &Client, address: &Url) -> Option<Url> {
    let logo = address.join("/favicon.ico").ok()?;
    let answer = open(http, logo.clone()).await?;
    let kind = answer.headers().get(CONTENT_TYPE)?.to_str().ok()?;
    (answer.status().is_success() && kind.starts_with("image/")).then_some(logo)
}

async fn text(mut answer: Response) -> String {
    let mut bytes = Vec::new();
    while let Ok(Some(part)) = answer.chunk().await {
        bytes.extend_from_slice(&part);
        if bytes.len() > READ {
            break;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn find(html: &str, address: &Url) -> Proposal {
    // Lowercase ASCII has the same length, so the positions match.
    let lower = html.to_ascii_lowercase();
    let name = lower.find("<title").and_then(|start| {
        let from = start + lower[start..].find('>')? + 1;
        let to = from + lower[from..].find("</title")?;
        let words: Vec<&str> = html[from..to].split_whitespace().collect();
        Some(decode(&words.join(" "))).filter(|name| !name.is_empty())
    });
    let mut best: Option<(u8, Url)> = None;
    for (start, _) in lower.match_indices("<link") {
        let Some(end) = lower[start..].find('>') else {
            break;
        };
        let tag = &html[start..start + end];
        let rel = attribute(tag, "rel").unwrap_or_default().to_lowercase();
        let Some(href) = attribute(tag, "href") else {
            continue;
        };
        // From the sharpest to the smallest.
        let rank = match rel.as_str() {
            "icon" | "shortcut icon" if href.to_lowercase().contains(".svg") => 3,
            "apple-touch-icon" => 2,
            "icon" | "shortcut icon" => 1,
            _ => continue,
        };
        let icon = address.join(&decode(&href)).ok();
        let icon = icon.filter(|icon| matches!(icon.scheme(), "http" | "https"));
        if let Some(icon) = icon.filter(|_| best.as_ref().is_none_or(|(old, _)| rank > *old)) {
            best = Some((rank, icon));
        }
    }
    Proposal {
        name,
        icon: best.map(|(_, icon)| icon),
    }
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let start = from + found;
        from = start + name.len();
        let rest = tag[from..].trim_start();
        if !lower[..start].ends_with(|c: char| c.is_ascii_whitespace()) || !rest.starts_with('=') {
            continue;
        }
        let value = rest[1..].trim_start();
        return Some(match value.chars().next()? {
            quote @ ('"' | '\'') => value[1..].split(quote).next()?.to_string(),
            _ => value.split_whitespace().next()?.to_string(),
        });
    }
    None
}

fn decode(text: &str) -> String {
    [
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&#x27;", "'"),
        ("&nbsp;", " "),
        ("&amp;", "&"),
    ]
    .iter()
    .fold(text.to_string(), |text, (code, sign)| {
        text.replace(code, sign)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use axum::response::Html;
    use axum::routing::get;
    use axum::Router;

    fn at(html: &str) -> Proposal {
        find(html, &Url::parse("http://nas.lan/app/").expect("address"))
    }

    #[test]
    fn finds_the_title_and_the_sharpest_logo() {
        let found = at(r#"<HTML><head><title lang="en">
              Tom &amp; Jerry </title>
            <link rel="icon" href="small.png"><link href='/big.png' rel='apple-touch-icon'>
            <link rel=icon href=logo.svg type="image/svg+xml"><link rel="stylesheet" href="x.css">"#);
        assert_eq!(found.name.as_deref(), Some("Tom & Jerry"));
        assert_eq!(
            found.icon.expect("icon").as_str(),
            "http://nas.lan/app/logo.svg"
        );
    }

    #[test]
    fn leaves_empty_what_a_page_does_not_say() {
        for html in [
            "",
            "<title></title>",
            "<title>cut",
            "<link rel=\"icon\"",
            r#"<link rel="icon" href="data:image/png;base64,AA">"#,
            r#"<link rel="icon" data-href="x.png">"#,
        ] {
            assert_eq!(at(html), Proposal::default(), "{html}");
        }
    }

    #[tokio::test]
    async fn tries_the_usual_logo_and_accepts_silence() {
        let routes = Router::new()
            .route("/", get(async || Html("<title>Router</title>")))
            .route(
                "/off",
                get(async || (StatusCode::BAD_GATEWAY, Html("<title>502</title>"))),
            )
            .route(
                "/favicon.ico",
                get(async || ([(CONTENT_TYPE, "image/x-icon")], "logo")),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await;
        let listener = listener.expect("port");
        let address = format!("http://{}/", listener.local_addr().expect("address"));
        tokio::spawn(async move { axum::serve(listener, routes).await });

        let http = Client::new();
        let found = propose(&http, Url::parse(&address).expect("address")).await;
        assert_eq!(found.name.as_deref(), Some("Router"));
        assert_eq!(
            found.icon.expect("icon").as_str(),
            format!("{address}favicon.ico")
        );
        let off = Url::parse(&format!("{address}off")).expect("address");
        let found = propose(&http, off).await;
        assert!(found.name.is_none() && found.icon.is_some());
        let silent = Url::parse("http://127.0.0.1:1/").expect("address");
        assert_eq!(propose(&http, silent).await, Proposal::default());
    }
}
