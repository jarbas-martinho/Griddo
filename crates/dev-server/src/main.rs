//! Starts the development server.

use std::{env, error::Error, time::Duration};

use griddo_dev_server::{Options, router};
use tokio::net::TcpListener;

/// Only this computer can reach the server, unless somebody says otherwise.
const ADDRESS: &str = "127.0.0.1:4870";

/// Close to what a real iPhone takes, in milliseconds.
const DELAY: u64 = 60;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let delay = match env::var("GRIDDO_DEV_DELAY_MS") {
        Ok(delay) => delay.parse()?,
        Err(_) => DELAY,
    };
    let options = Options {
        delay: Duration::from_millis(delay),
        site: env::var_os("GRIDDO_DEV_SITE").map(Into::into),
    };
    let address = env::var("GRIDDO_DEV_ADDRESS").unwrap_or_else(|_| ADDRESS.to_owned());
    let listener = TcpListener::bind(address).await?;
    let address = listener.local_addr()?;
    println!("Griddo, with a made-up iPhone, at http://{address}");
    // A page that listens to the events never lets go, so there is no point in waiting for it.
    tokio::select! {
        ended = axum::serve(listener, router(&options)?) => Ok(ended?),
        asked = tokio::signal::ctrl_c() => Ok(asked?),
    }
}
