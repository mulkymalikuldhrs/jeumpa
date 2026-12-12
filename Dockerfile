# jeumpa-serve in a small image: one binary, one bundle, one port.
#
#   docker build -t jeumpa-serve .
#   docker run --rm -p 8080:8080 jeumpa-serve
#   curl -s http://127.0.0.1:8080/health
#
# The build stage needs network access for crates.io; the runtime stage does
# not, and the server makes no outgoing connection.

FROM rust:1.88-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
RUN cargo build --release -p jeumpa-serve

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 --create-home jeumpa
COPY --from=build /src/target/release/jeumpa-serve /usr/local/bin/jeumpa-serve
COPY runs/002-wdbc-baseline /bundle
USER jeumpa
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s \
  CMD bash -c 'exec 3<>/dev/tcp/127.0.0.1/8080; printf "GET /health HTTP/1.1\r\nHost: localhost\r\n\r\n" >&3; head -1 <&3 | grep -q "200"'
ENTRYPOINT ["/usr/local/bin/jeumpa-serve"]
CMD ["serve", "--bundle", "/bundle", "--addr", "0.0.0.0:8080"]
