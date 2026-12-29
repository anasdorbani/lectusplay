# The build image plus what libmpv needs. Ubuntu's or Debian's own libmpv is GPL, so the app ships this one instead.
FROM lectusplay-build
RUN apt-get update && apt-get install -y --no-install-recommends \
    nasm meson python3-jinja2 python3-markupsafe python3-venv gperf libssl-dev libpulse-dev libasound2-dev libfribidi-dev libharfbuzz-dev libfreetype-dev \
    libfontconfig-dev libdrm-dev libegl-dev libgl-dev zlib1g-dev hwdata \
  && python3 -m venv /opt/meson && /opt/meson/bin/pip install --no-cache-dir meson==1.9.1 jinja2 && rm -rf /var/lib/apt/lists/*
ENV PATH=/opt/meson/bin:$PATH
