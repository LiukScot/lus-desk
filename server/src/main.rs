use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tracing_subscriber::EnvFilter;

mod api;
mod auth;
mod bookmark;
mod catalog;
mod desk;
mod docker;
mod gallery;
mod history;
mod host;
mod keys;
mod live;
mod services;
mod store;

use api::App;
use auth::Auth;
use history::Glances;
use keys::Keys;
use live::Live;
use services::Services;
use store::Store;

const SERVICE_TIMEOUT: Duration = Duration::from_secs(10);

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let store = Store::new(PathBuf::from(
        env("LUS_DESK_DATA").unwrap_or_else(|| "/data".into()),
    ));
    let port: u16 = env("LUS_DESK_PORT")
        .unwrap_or_else(|| "8080".into())
        .parse()
        .map_err(|_| "LUS_DESK_PORT must be a port number, like 8080")?;
    let hosts = env("LUS_DESK_HOSTS").unwrap_or_default();
    let hosts = hosts.split(',').map(|host| host.trim().to_string());

    let desk = desk::load(&store.file())?;
    // A service that answers with a redirect would get the key sent elsewhere.
    let http = reqwest::Client::builder()
        .timeout(SERVICE_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let glances = env("LUS_DESK_GLANCES").map(|url| Glances::new(http.clone(), &url));
    let keys = Arc::new(Keys::load(store.keys())?);
    let services = Services::new(http.clone(), env).with_keys(keys.clone());
    let live = Live::new(desk, services, http, env("LUS_DESK_DOCKER"));
    live.start(glances);
    let app = App::new(live, Auth::new(env("LUS_DESK_PASSWORD")), store, keys)?;
    let app = api::router(app, hosts.filter(|host| !host.is_empty()).collect());

    let address = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, "Lu's Desk is listening");
    // An open page never closes its stream of updates, so there is no waiting
    // for the visitors to leave.
    tokio::select! {
        result = axum::serve(listener, app) => result?,
        () = stop_signal() => {}
    }
    Ok(())
}

async fn stop_signal() {
    use tokio::signal::unix::{signal, SignalKind};
    let Ok(mut terminate) = signal(SignalKind::terminate()) else {
        tracing::error!("[developer] Cannot listen for the stop signal");
        return std::future::pending().await;
    };
    tokio::select! {
        _ = terminate.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
