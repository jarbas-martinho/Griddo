# syntax=docker/dockerfile:1

# To develop and to check, never to install: the program needs the window and the USB cable.
#
#   docker compose up --build         the interface at http://127.0.0.1:5173 (see compose.yaml)
#   docker build --target checks .    the checks of .github/workflows/ci.yml that run on Linux
#   docker compose run --rm --build contacts    the test of the contacts of iCloud, in the terminal
#
# The versions of Rust, Node and Playwright are the ones of .github and of apps/desktop.

FROM rust:1.97.0-slim-bookworm AS rust
ENV CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
RUN useradd --create-home --uid 1000 griddo && install -d -o griddo -g griddo /griddo /griddo/target
WORKDIR /griddo


FROM rust AS sources
USER griddo
COPY --chown=1000:1000 .cargo .cargo
COPY --chown=1000:1000 Cargo.toml Cargo.lock ./
COPY --chown=1000:1000 crates crates
# The server reads the policy of the window, and Cargo wants to see every crate of the workspace.
COPY --chown=1000:1000 apps/desktop/src-tauri apps/desktop/src-tauri


FROM sources AS service-build
RUN --mount=type=cache,id=griddo-registry,target=/usr/local/cargo/registry,uid=1000,gid=1000,sharing=locked \
    --mount=type=cache,id=griddo-service,target=/griddo/target,uid=1000,gid=1000,sharing=locked \
    cargo build --locked -p griddo-dev-server && \
    cp target/debug/griddo-dev-server /home/griddo/


# griddo-dev-server with its made-up iPhones.
FROM debian:12.15-slim AS service
RUN useradd --create-home --uid 1000 griddo
# The image comes without certificates, and the AI of whoever has a key is on the internet.
COPY --from=rust /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=service-build /home/griddo/griddo-dev-server /usr/local/bin/
USER griddo
ENV GRIDDO_DEV_ADDRESS=0.0.0.0:4870
EXPOSE 4870
CMD ["griddo-dev-server"]


FROM sources AS contacts-build
RUN --mount=type=cache,id=griddo-registry,target=/usr/local/cargo/registry,uid=1000,gid=1000,sharing=locked \
    --mount=type=cache,id=griddo-service,target=/griddo/target,uid=1000,gid=1000,sharing=locked \
    cargo build --locked -p griddo-contacts-icloud --example check && \
    cp target/debug/examples/check /home/griddo/


# Talks to a real iCloud account. Only "write-test" changes something there: one made-up contact.
FROM debian:12.15-slim AS contacts
RUN useradd --create-home --uid 1000 griddo && install -d -m 700 -o griddo -g griddo /copies
COPY --from=rust /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/
COPY --from=contacts-build /home/griddo/check /usr/local/bin/griddo-contacts-check
USER griddo
ENV GRIDDO_CONTACTS_COPIES=/copies
ENTRYPOINT ["griddo-contacts-check"]


FROM node:24.24.0-bookworm-slim AS interface-packages
RUN install -d -o node -g node /griddo /griddo/apps /griddo/apps/desktop
WORKDIR /griddo/apps/desktop
USER node
COPY --chown=1000:1000 apps/desktop/package.json apps/desktop/package-lock.json ./
# Whoever uses a registry of their own adds: --secret id=npmrc,src=<their .npmrc>
RUN --mount=type=secret,id=npmrc,target=/home/node/.npmrc,uid=1000,required=false \
    --mount=type=cache,target=/home/node/.npm,uid=1000,gid=1000 \
    npm ci --no-audit --no-fund


# Vite with live reload. The folder src comes from the computer (see compose.yaml).
FROM interface-packages AS interface
COPY --chown=1000:1000 apps/desktop ./
ENV GRIDDO_DEV_HOST=0.0.0.0
EXPOSE 5173
CMD ["node_modules/.bin/vite"]


FROM rust AS check-rust
# The crate of the window compiles against the libraries of the system.
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    apt-get update && \
    apt-get install -y --no-install-recommends libdbus-1-dev libwebkit2gtk-4.1-dev pkg-config
RUN rustup component add clippy rustfmt
USER griddo
COPY --chown=1000:1000 . .
RUN --mount=type=cache,id=griddo-registry,target=/usr/local/cargo/registry,uid=1000,gid=1000,sharing=locked \
    --mount=type=cache,id=griddo-checks,target=/griddo/target,uid=1000,gid=1000,sharing=locked \
    <<'EOF'
set -eux
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
bash scripts/check-bindings.sh
touch /home/griddo/passed
EOF


FROM interface-packages AS check-interface
COPY --chown=1000:1000 . /griddo/
RUN node ../../scripts/check-versions.mjs
RUN npm run typecheck
RUN npm run lint
RUN npm test
RUN npm run build
RUN touch /home/node/passed


# The tag is the version of @playwright/test, because each version only drives its own browsers.
FROM mcr.microsoft.com/playwright:v1.66.1-noble AS check-browser
COPY --from=service-build /home/griddo/griddo-dev-server /usr/local/bin/
COPY --from=check-interface --chown=pwuser:pwuser /griddo /griddo
WORKDIR /griddo/apps/desktop
USER pwuser
ENV GRIDDO_DEV_SITE=/griddo/apps/desktop/dist
# Only so that it waits: with Cargo at work on the same computer, a browser goes for many seconds without drawing.
COPY --from=check-rust /home/griddo/passed /tmp/rust
# There is no Cargo here, so the tests take the server that is already at its usual address, thanks
# to reuseExistingServer in playwright.config.ts. Neither of them needs a network.
RUN --network=none griddo-dev-server & npm run e2e
RUN touch /home/pwuser/passed


# Everything passed when this one can be built.
FROM scratch AS checks
COPY --from=check-rust /home/griddo/passed /rust
COPY --from=check-interface /home/node/passed /interface
COPY --from=check-browser /home/pwuser/passed /browser
