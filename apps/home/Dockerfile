# Built from the main folder, since the core is shared with the app: docker build -f apps/home/Dockerfile -t lectusplay-home .
# For both kinds of computer: docker buildx build --platform linux/amd64,linux/arm64 -f apps/home/Dockerfile .
# With the web app in it when apps/pack/web.sh made apps/home/web.pack before.
FROM --platform=$BUILDPLATFORM rust:1-slim AS build
ARG TARGETARCH
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl xz-utils && mkdir -p /empty/data/library /licences
WORKDIR /w/apps/home
COPY apps/pack/musl.sh ../pack/
ENV TOOLS=/tools
RUN mkdir -p /tools
COPY apps/home/Cargo.toml apps/home/Cargo.lock apps/home/build.rs apps/home/web.pac[k] ./
COPY apps/home/src src
COPY apps/home/lists lists
COPY apps/home/library library
COPY apps/home/know know
COPY apps/home/convert convert
COPY apps/home/moving moving
COPY apps/home/record record
COPY apps/home/together together
COPY apps/cast/Cargo.toml ../cast/
COPY apps/cast/src ../cast/src
COPY apps/core ../core
COPY apps/lectusplay/rust/src/api ../lectusplay/rust/src/api
COPY app/src/main/assets/known.txt /w/app/src/main/assets/
COPY apps/screens/web ../screens/web
COPY design/brand/faces.json /w/design/brand/
COPY docs/api.yaml /w/docs/
RUN case "$TARGETARCH" in arm64) t=aarch64 ;; *) t=x86_64 ;; esac; t=$t-unknown-linux-musl; \
  rustup target add $t && bash -c "source ../pack/musl.sh && cargo build --release --locked --target $t" && cp target/$t/release/lectusplay-home /lectusplay-home

# ffmpeg with the drivers of Intel and AMD chips, for films that a device cannot play as they are: the build of the Jellyfin project, unchanged. It is under the GPL 3, a program of its own, and the server works without it.
# Its packages are only unpacked, so an image for the other kind of processor needs no emulation. What curl brings along here does not count as there.
FROM --platform=$BUILDPLATFORM debian:trixie-20261123-slim AS ffmpeg
ARG TARGETARCH
ENV V=8.1.4-1
RUN set -eu; a=${TARGETARCH:-$(dpkg --print-architecture)}; \
  case $a in amd64) sum=0843ff56bfde8a446d3fbd9c27d547e6324efe475d49b548485a95e91f408a5d ;; arm64) sum=ef50bbd6160a069fc07db508d78b3e49e773eeffad1e85687429af71714faba6 ;; *) echo "No ffmpeg for $a"; exit 1 ;; esac; \
  dpkg --add-architecture $a; dpkg-query -W -f '${Package}\n' | sort > /had; cp -r /var/lib/dpkg /as-it-was; apt-get update; apt-get install -y --no-install-recommends ca-certificates curl; \
  from=https://github.com/jellyfin/jellyfin-ffmpeg/releases/download/v$V/jellyfin-ffmpeg8_$V-trixie_$a.deb; curl -fsSL --retry 4 -o /ffmpeg.deb "$from"; echo "$sum  /ffmpeg.deb" | sha256sum -c -; \
  apt-get clean; apt-get install -y -o Dir::State::status=/as-it-was/status --download-only --no-install-recommends /ffmpeg.deb fonts-dejavu-core fontconfig-config; \
  mkdir -p /root-of-it/licences; cd /var/cache/apt/archives; for p in /ffmpeg.deb *.deb; do n=$(dpkg-deb -f "$p" Package); grep -qx "$n" /had || { dpkg-deb -x "$p" /root-of-it; echo "$n $(dpkg-deb -f "$p" Version)"; }; done | sort > /packages; \
  cd /root-of-it; mkdir -p etc/fonts/conf.d; for f in usr/share/fontconfig/conf.avail/*; do ln -sf "/$f" etc/fonts/conf.d/; done; rm -rf usr/share/man usr/share/locale usr/share/lintian usr/share/bug; \
  { echo "ffmpeg $V of the Jellyfin project, under the GNU General Public License 3, whose text follows."; echo "From: $from (SHA-256 $sum), unchanged."; echo "Its source, and all that is needed to build it again: https://github.com/jellyfin/jellyfin-ffmpeg/tree/v$V"; \
    echo "What each of its parts is under: /usr/share/doc/jellyfin-ffmpeg8/copyright. Another ffmpeg can take its place with HOME_FFMPEG."; echo; echo "With it came these packages of Debian 13, whose licences are in /usr/share/doc and whose source is at https://snapshot.debian.org:"; cat /packages; echo; cat /usr/share/common-licenses/GPL-3; } > licences/ffmpeg.txt

FROM debian:trixie-20261123-slim
LABEL org.opencontainers.image.source=https://github.com/anasdorbani/lectusplay org.opencontainers.image.description="Keeps the LectusPlay apps of one home together" org.opencontainers.image.licenses="MIT AND GPL-3.0-or-later"
COPY --from=ffmpeg /root-of-it/ /
COPY --from=build /lectusplay-home /
COPY --from=build /licences /licences
COPY --from=build --chown=1000:1000 --chmod=700 /empty/data /data
USER 1000:1000
ENV HOME_DATA=/data HOME_FFMPEG=/usr/lib/jellyfin-ffmpeg/ffmpeg
VOLUME /data
EXPOSE 18333
# Every answer is on the disk before it is given, so it can be stopped at any moment.
STOPSIGNAL SIGKILL
HEALTHCHECK --interval=60s --timeout=5s CMD ["/lectusplay-home", "check"]
ENTRYPOINT ["/lectusplay-home"]
