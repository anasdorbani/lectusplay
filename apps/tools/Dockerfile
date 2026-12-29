# Everything needed to build and test the phone and computer app on Linux, without touching the computer it runs on.
FROM debian:12
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl git unzip xz-utils zip file python3 \
    clang cmake make ninja-build pkg-config lld libgtk-3-dev liblzma-dev libstdc++-12-dev \
    libmpv-dev mpv ffmpeg xvfb xauth libgl1-mesa-dri libegl1 libgles2 mesa-utils \
    pulseaudio imagemagick x11-utils fonts-dejavu-core \
  && rm -rf /var/lib/apt/lists/*
RUN git config --system --add safe.directory '*'
