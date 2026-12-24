//! What goes through the proxy of the system and what does not.

#![allow(clippy::unwrap_used)]

mod common;

use std::{
    env,
    io::{BufRead, BufReader},
    iter,
    net::TcpListener,
    process::Command,
    sync::mpsc,
    thread,
    time::Duration,
};

use common::assistant;

/// Tells the second run of this test, which has a proxy, where to ask.
const ADDRESS: &str = "GRIDDO_TEST_ADDRESS";

/// Tells the first line of each connection. Nobody gets an answer.
fn listen() -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let (sender, lines) = mpsc::channel();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut line = String::new();
            let mut stream = BufReader::new(stream.unwrap());
            stream.read_line(&mut line).unwrap();
            sender.send(line).unwrap();
        }
    });
    (address, lines)
}

#[tokio::test]
async fn only_what_is_far_goes_through_the_proxy() {
    if let Ok(address) = env::var(ADDRESS) {
        for provider in ["other", "anthropic"] {
            assert!(assistant(provider, &address).models().await.is_err());
        }
        return;
    }
    let (proxy, through_the_proxy) = listen();
    let (server, straight) = listen();
    // The proxy comes from the environment, which only another process can have different.
    let ask = |address: &str| {
        let mut again = Command::new(env::current_exe().unwrap());
        again.args(["--exact", "only_what_is_far_goes_through_the_proxy"]);
        for name in ["http_proxy", "https_proxy", "all_proxy"] {
            again.env(name, &proxy).env(name.to_uppercase(), &proxy);
        }
        again.env_remove("no_proxy").env_remove("NO_PROXY");
        let output = again.env(ADDRESS, address).output().unwrap();
        assert!(output.status.success());
    };
    let is_asked = |lines: &mpsc::Receiver<String>, start: &str| {
        let next = || lines.recv_timeout(Duration::from_secs(5)).ok();
        iter::from_fn(next).any(|line| line.starts_with(start))
    };

    for name in ["127.0.0.1", "localhost"] {
        ask(&server.replace("127.0.0.1", name));
        assert!(through_the_proxy.try_recv().is_err(), "{name}");
        assert!(is_asked(&straight, "GET /models"));
        assert!(is_asked(&straight, "GET /v1/models"));
    }

    ask("https://ai.example");
    assert!(is_asked(&through_the_proxy, "CONNECT ai.example:443"));
}
