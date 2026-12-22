# syntax=docker/dockerfile:1
FROM ubuntu:24.04@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09
LABEL org.opencontainers.image.source="https://github.com/e6qu/e6paint"
COPY --chmod=755 e6paint-server /usr/local/bin/e6paint-server
RUN install -d -o 10001 -g 10001 -m 0770 /var/lib/e6paint
ENV E6PAINT_SERVER_DB=/var/lib/e6paint/server.db
WORKDIR /var/lib/e6paint
USER 10001:10001
EXPOSE 7456
ENTRYPOINT ["/usr/local/bin/e6paint-server"]
