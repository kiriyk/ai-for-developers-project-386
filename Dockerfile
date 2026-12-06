FROM eclipse-temurin:21.0.6_7-jre-jammy AS java

FROM node:24.22.3-bookworm-slim AS frontend
COPY --from=java /opt/java/openjdk /opt/java/openjdk
ENV PATH="/opt/java/openjdk/bin:${PATH}"
WORKDIR /src
COPY package.json package-lock.json ./
COPY frontend/package.json frontend/package.json
RUN npm ci
COPY api api
COPY openapitools.json ./
COPY frontend frontend
RUN npm run generate && npm run build --workspace frontend

FROM rust:1.93.1-bookworm AS backend
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY backend backend
COPY --from=frontend /src/backend/generated backend/generated
RUN cargo build --release --locked --package okoshko_backend --jobs 1

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=backend /src/target/release/okoshko_backend /usr/local/bin/okoshko
COPY --from=frontend /src/frontend/dist /app/frontend
RUN install -d -o 10001 -g 10001 /data
USER 10001:10001
ENV OKOSHKO_LISTEN_ADDR=0.0.0.0:3000 \
    OKOSHKO_FRONTEND_DIR=/app/frontend \
    OKOSHKO_DATABASE_PATH=/data/okoshko.sqlite3
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/okoshko"]
