# Built from the folder apps, since the rules for records and logins are shared with the app: docker build -f home/Dockerfile -t lectusplay-home ..
# For both kinds of computer: docker buildx build --platform linux/amd64,linux/arm64 -f home/Dockerfile ..
FROM --platform=$BUILDPLATFORM rust:1-alpine AS build
ARG TARGETARCH
RUN apk add --no-cache musl-dev && mkdir -p /empty/data
WORKDIR /w/home
COPY home/Cargo.toml home/Cargo.lock ./
COPY home/src src
COPY core/src/records.rs core/src/login.rs /w/core/src/
# Rust brings all that is needed to build for the other kind, too.
ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
RUN case "$TARGETARCH" in arm64) t=aarch64 ;; *) t=x86_64 ;; esac; t=$t-unknown-linux-musl; \
  rustup target add $t && cargo build --release --locked --target $t && cp target/$t/release/lectusplay-home /lectusplay-home

# Nothing in it but the program.
FROM scratch
LABEL org.opencontainers.image.source=https://github.com/anasdorbani/lectusplay org.opencontainers.image.description="Keeps the LectusPlay apps of one home together" org.opencontainers.image.licenses=MIT
COPY --from=build /lectusplay-home /lectusplay-home
COPY --from=build --chown=1000:1000 --chmod=700 /empty/data /data
USER 1000:1000
ENV HOME_DATA=/data
VOLUME /data
EXPOSE 18333
# Every answer is on the disk before it is given, so it can be stopped at any moment.
STOPSIGNAL SIGKILL
HEALTHCHECK --interval=60s --timeout=5s CMD ["/lectusplay-home", "check"]
ENTRYPOINT ["/lectusplay-home"]
