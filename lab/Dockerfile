FROM golang:1.26.12-bookworm@sha256:3b99e9aac875be108f84977411858dff8155b1ee26f154a4c025139f7b3353ff AS build
WORKDIR /src
COPY main.go .
RUN go mod init lab && CGO_ENABLED=0 go build -trimpath -o /out/lab .

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
RUN mkdir -p /srv/docs /srv/private \
    && echo "Terms: this shop is a test target." > /srv/docs/terms.txt \
    && echo "FLAG{path-traversal-private-note}" > /srv/private/note.txt
COPY --from=build /out/lab /usr/local/bin/lab
USER 65534:65534
EXPOSE 8080
CMD ["/usr/local/bin/lab"]
