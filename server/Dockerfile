FROM docker.io/library/rust:1.100-slim-trixie AS build
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# Zwei Compiler gleichzeitig schonen einen kleinen Server.
RUN cargo build --locked --release -j 2 -p wyrmveil-broker

FROM docker.io/library/debian:trixie-slim
COPY --from=build /app/target/release/wyrmveil-broker /usr/local/bin/wyrmveil-broker
USER 10001:10001
EXPOSE 8080/tcp
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s --start-interval=1s CMD ["/usr/local/bin/wyrmveil-broker","gesund"]
ENTRYPOINT ["/usr/local/bin/wyrmveil-broker"]
