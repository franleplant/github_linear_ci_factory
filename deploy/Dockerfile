# What an installation runs. Build it from the top of the repository:
#   docker build -f deploy/Dockerfile --target server -t plumbline .
#   docker build -f deploy/Dockerfile --target runner -t plumbline-runner .

FROM node:22-bookworm-slim AS web
WORKDIR /source
COPY web/package.json web/package-lock.json web/
RUN cd web && npm ci --no-audit --no-fund
COPY . .
RUN cd web && npm run build

FROM rust:1.97-bookworm AS programs
WORKDIR /source
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/source/target \
    cargo build --release --locked -p server -p runner -p practice \
    && mkdir /programs && cp target/release/server target/release/runner target/release/practice /programs/

FROM ubuntu:26.04 AS server
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl ffmpeg git && rm -rf /var/lib/apt/lists/*
RUN useradd --uid 10001 --create-home --home-dir /var/lib/plumbline plumbline
COPY --from=programs /programs/server /usr/local/bin/plumbline
COPY --from=web /source/web/dist /usr/share/plumbline/web
USER plumbline
# Files and working copies are kept here, in the folders the program uses if it is told nothing else.
WORKDIR /var/lib/plumbline
RUN mkdir plumbline-files plumbline-copies backups
VOLUME /var/lib/plumbline
EXPOSE 8080 2222
HEALTHCHECK --interval=5s --timeout=5s --start-period=60s CMD curl -fsS http://127.0.0.1:8080/health
ENTRYPOINT ["plumbline"]
CMD ["serve", "--listen", "0.0.0.0:8080", "--web", "/usr/share/plumbline/web", "--ssh", "0.0.0.0:2222"]

FROM ubuntu:26.04 AS runner
RUN apt-get update && apt-get install -y --no-install-recommends \
    bubblewrap ca-certificates git gzip skopeo tar uidmap umoci util-linux && rm -rf /var/lib/apt/lists/*
# The users that steps have outside their own container. The program always takes these.
RUN echo root:100000:65536 | tee /etc/subuid > /etc/subgid
COPY --from=programs /programs/runner /usr/local/bin/plumbline-runner
WORKDIR /var/lib/plumbline-runner
VOLUME /var/lib/plumbline-runner
ENTRYPOINT ["plumbline-runner"]
CMD ["--help"]

# Only for scripts/demo.py: a stand-in for a model, with prepared answers.
FROM ubuntu:26.04 AS practice
COPY --from=programs /programs/practice /usr/local/bin/practice
USER 10001
EXPOSE 9100
ENTRYPOINT ["practice"]
CMD ["--help"]
