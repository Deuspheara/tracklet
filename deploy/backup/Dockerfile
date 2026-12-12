# pg_dump / pg_restore of the database's own version, an S3 client, and age for the off-site copy.
# age comes from its own release, pinned by checksum: Debian's is too old for post-quantum keys
# (age 1.3 or later). To update, change both addresses and both checksums.
FROM scratch AS age-amd64
ADD --checksum=sha256:63d2f666efd5456eff86c956449ecb322f2b6eb6c5a5af4714ebb318650867cd \
    https://github.com/FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-linux-amd64.tar.gz /age.tar.gz
FROM scratch AS age-arm64
ADD --checksum=sha256:2d6f8a8c3eb30f365103993601a71fce71e57eeccf6a4c43c42192f899eab436 \
    https://github.com/FiloSottile/age/releases/download/v1.4.0/age-v1.4.0-linux-arm64.tar.gz /age.tar.gz
# Only the one of the image's architecture is downloaded.
FROM age-${TARGETARCH} AS age

FROM postgres:18@sha256:c699303802144847d238196173655dbbecf7a96aeca1565f2b02eb671a1f0b6b
RUN apt-get update \
 && apt-get install -y --no-install-recommends awscli ca-certificates \
 && rm -rf /var/lib/apt/lists/*
COPY --from=age /age.tar.gz /tmp/age.tar.gz
RUN tar -xzf /tmp/age.tar.gz -C /usr/local/bin --strip-components=1 --no-same-owner \
    age/age age/age-keygen \
 && rm /tmp/age.tar.gz \
 && age --version
COPY lib.sh /usr/local/lib/tracklet-backup.sh
COPY backup.sh /usr/local/bin/tracklet-backup
COPY restore.sh /usr/local/bin/tracklet-restore
COPY schedule.sh /usr/local/bin/tracklet-backup-schedule
COPY fresh.sh /usr/local/bin/tracklet-backup-fresh
COPY ensure-bucket.sh /usr/local/bin/tracklet-ensure-bucket
COPY offsite.sh /usr/local/bin/tracklet-offsite
RUN chmod 755 /usr/local/bin/tracklet-*
STOPSIGNAL SIGTERM
ENTRYPOINT []
CMD ["tracklet-backup-schedule"]
