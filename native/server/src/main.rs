mod probe;
mod website;
use tora_server::{cli, site, Result};

use std::{process::ExitCode, sync::Arc};
use tokio::net::TcpListener;

#[tokio::main(worker_threads = 2)]
async fn main() -> ExitCode {
    if let Err(error) = run().await {
        eprintln!("tora-server: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

async fn run() -> Result<()> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--prepare-site")
    {
        return website::prepare(std::env::args_os().skip(2).collect());
    }
    let Some(options) = cli::Options::parse()? else {
        return Ok(());
    };
    if options.mode == cli::Mode::Health {
        return probe::health(options.bind, &options.revision).await;
    }
    let site = Arc::new(site::Site::open(&options)?);
    let router = axum::Router::new().fallback(site::serve).with_state(site);
    if options.mode == cli::Mode::Probe {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?;
        let task = tokio::spawn(async move { axum::serve(listener, router).await });
        let result = probe::check(address, &options).await;
        task.abort();
        return result;
    }

    let listener = TcpListener::bind(options.bind).await?;
    println!(
        "Tora server listening on http://{}/",
        listener.local_addr()?
    );
    axum::serve(listener, router)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
