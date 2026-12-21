# syntax=docker/dockerfile:1
FROM caddy:2.10.2-alpine AS web
LABEL org.opencontainers.image.source="https://github.com/e6qu/e6paint"
COPY --from=web-dist / /srv/e6paint/
COPY Caddyfile /etc/caddy/Caddyfile
COPY --chmod=755 web-entrypoint.sh /usr/local/bin/e6paint-web
RUN mkdir -p /run/e6paint /data /config && chown -R 10001:10001 /run/e6paint /data /config
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/e6paint-web"]

FROM debian:bookworm-slim AS relay
LABEL org.opencontainers.image.source="https://github.com/e6qu/e6paint"
RUN apt-get update \
    && apt-get install -y --no-install-recommends sqlite3 \
    && rm -rf /var/lib/apt/lists/* \
    && install -d -o 10001 -g 10001 -m 0770 /var/lib/e6paint
COPY --from=relay-bin --chmod=755 /e6-relay /usr/local/bin/e6-relay
COPY --chmod=755 relay-entrypoint.sh /usr/local/bin/e6paint-relay
ENV E6PAINT_RELAY_ADDR=0.0.0.0:8480 \
    E6PAINT_RELAY_DB=/var/lib/e6paint/relay.db \
    SQLITE_TMPDIR=/var/lib/e6paint
USER 10001:10001
EXPOSE 8480
ENTRYPOINT ["/usr/local/bin/e6paint-relay"]
