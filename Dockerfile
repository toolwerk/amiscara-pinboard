# Ein Programm, ein Volume. Vor dem Bauen einmal scripts/toolwerk-dist.sh.
FROM rust:1.100-trixie AS build
WORKDIR /src
COPY . .
RUN test -f .toolwerk/dist/manifest.json || { echo "Toolwerk UI fehlt. Bitte zuerst scripts/toolwerk-dist.sh ausführen." >&2; exit 1; }
RUN cargo build --release --locked -p pinboard-app && mkdir -p /out/data && cp target/release/pinboard /out/pinboard && python3 scripts/lizenzen.py /out/lizenzen

FROM gcr.io/distroless/cc-debian13:nonroot
LABEL org.opencontainers.image.title="Amiscara Pinboard" \
      org.opencontainers.image.source="https://github.com/toolwerk/amiscara-pinboard" \
      org.opencontainers.image.licenses="AGPL-3.0-only"
COPY --from=build /out/pinboard /usr/local/bin/pinboard
# Die Texte zu allem, was im Programm steckt
COPY --from=build /out/lizenzen /usr/share/licenses/pinboard
COPY --from=build --chown=65532:65532 /out/data /data
ENV PINBOARD_LISTEN=0.0.0.0:8080 PINBOARD_DATA=/data
VOLUME /data
EXPOSE 8080
USER 65532:65532
HEALTHCHECK --interval=30s --timeout=5s --start-period=5s CMD ["/usr/local/bin/pinboard", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/pinboard"]
CMD ["serve"]
