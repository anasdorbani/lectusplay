# Built from the main folder, since the core is shared with the app: docker build -f apps/home/Dockerfile -t lectusplay-home .
# For both kinds of computer: docker buildx build --platform linux/amd64,linux/arm64 -f apps/home/Dockerfile .
# With the web app in it when apps/pack/web.sh made apps/home/web.pack before.
FROM --platform=$BUILDPLATFORM rust:1-slim AS build
ARG TARGETARCH
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl make xz-utils && mkdir -p /empty/data /licences
WORKDIR /w/apps/home
COPY apps/pack/musl.sh apps/pack/ffmpeg_home.sh ../pack/
ENV TOOLS=/tools
# ffmpeg changes the sounds that browsers do not know. It is under the LGPL, in a program of its own, and the server works without it.
RUN case "$TARGETARCH" in arm64) a=aarch64 ;; *) a=x86_64 ;; esac; mkdir -p /tools && OUT=/out bash ../pack/ffmpeg_home.sh $a \
  && mv /out/ffmpeg-linux-* /ffmpeg && mv /out/ffmpeg-licence.txt /licences/ffmpeg.txt && cp ../pack/musl.sh ../pack/ffmpeg_home.sh /licences/
COPY apps/home/Cargo.toml apps/home/Cargo.lock apps/home/build.rs apps/home/web.pac[k] ./
COPY apps/home/src src
COPY apps/home/lists lists
COPY apps/home/library library
COPY apps/home/know know
COPY apps/home/convert convert
COPY apps/core ../core
COPY apps/lectusplay/rust/src/api ../lectusplay/rust/src/api
COPY app/src/main/assets/known.txt /w/app/src/main/assets/
RUN case "$TARGETARCH" in arm64) t=aarch64 ;; *) t=x86_64 ;; esac; t=$t-unknown-linux-musl; \
  rustup target add $t && bash -c "source ../pack/musl.sh && cargo build --release --locked --target $t" && cp target/$t/release/lectusplay-home /lectusplay-home

# Nothing in it but the program, and ffmpeg.
FROM scratch
LABEL org.opencontainers.image.source=https://github.com/anasdorbani/lectusplay org.opencontainers.image.description="Keeps the LectusPlay apps of one home together" org.opencontainers.image.licenses="MIT AND LGPL-2.1-or-later"
COPY --from=build /lectusplay-home /ffmpeg /
COPY --from=build /licences /licences
COPY --from=build --chown=1000:1000 --chmod=700 /empty/data /data
USER 1000:1000
ENV HOME_DATA=/data
VOLUME /data
EXPOSE 18333
# Every answer is on the disk before it is given, so it can be stopped at any moment.
STOPSIGNAL SIGKILL
HEALTHCHECK --interval=60s --timeout=5s CMD ["/lectusplay-home", "check"]
ENTRYPOINT ["/lectusplay-home"]
