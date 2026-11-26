# Build context: the repo root (the guard embeds site/ at compile time).
# Same Debian release as the distroless runtime below, so the C parts link against its glibc.
FROM rust:1.98-slim-bookworm AS build
WORKDIR /src
COPY guard/Cargo.toml guard/Cargo.lock guard/
RUN mkdir -p guard/src && echo 'fn main() {}' > guard/src/main.rs && touch guard/src/lib.rs \
    && cargo build --release --manifest-path guard/Cargo.toml && rm -rf guard/src
COPY site site
COPY guard guard
RUN touch guard/src/main.rs guard/src/lib.rs && cargo build --release --manifest-path guard/Cargo.toml

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/guard/target/release/tachos-guard /usr/local/bin/tachos-guard
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/tachos-guard"]
