# ────────────────────────────────────────────────────────────
#   Tools Support
#   Design and development, from first sketch to release:
#   Bielov Solutions · https://www.bielovsolutions.com
# ────────────────────────────────────────────────────────────
# The program is static, so the image holds nothing else.
FROM scratch
COPY tools-support-server /tools-support-server
ENV LISTEN=0.0.0.0:8080 DATA=/data
EXPOSE 8080
ENTRYPOINT ["/tools-support-server"]
