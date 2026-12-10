# pg_dump / pg_restore of the database's own version, an S3 client, and age for the off-site copy.
FROM postgres:18@sha256:c699303802144847d238196173655dbbecf7a96aeca1565f2b02eb671a1f0b6b
RUN apt-get update \
 && apt-get install -y --no-install-recommends age awscli ca-certificates \
 && rm -rf /var/lib/apt/lists/*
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
