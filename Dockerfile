# syntax=docker/dockerfile:1

FROM node:24-trixie-slim AS page
WORKDIR /src/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci
COPY frontend/ ./
RUN npm run build

# Alpine builds a program that needs no system libraries.
FROM rust:1.95-alpine AS server
RUN apk add --no-cache musl-dev gcc
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY server/ server/
COPY --from=page /src/frontend/dist frontend/dist
RUN cargo build --release --locked

FROM gcr.io/distroless/static-debian13:nonroot
COPY --from=server /src/target/release/lus-desk /usr/local/bin/lus-desk
COPY LICENSE /LICENSE
VOLUME /data
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/lus-desk"]
