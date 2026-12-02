FROM node:22-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ ./
RUN npm run build

FROM rust:1-slim AS server
WORKDIR /src
COPY . .
RUN cargo build --release -p corvia

FROM debian:stable-slim
RUN useradd --system corvia
COPY --from=server /src/target/release/corvia /usr/local/bin/corvia
COPY --from=web /web/dist /app/web/dist
WORKDIR /app
USER corvia
ENV CORVIA_ADDR=0.0.0.0:3000
EXPOSE 3000
CMD ["corvia", "server"]
