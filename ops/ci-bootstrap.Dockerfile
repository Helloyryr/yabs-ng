FROM debian:12
RUN apt-get update \
    && apt-get install -y --no-install-recommends shellcheck wget \
    && rm -rf /var/lib/apt/lists/*
