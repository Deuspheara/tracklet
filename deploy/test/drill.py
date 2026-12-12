#!/usr/bin/env python3
"""Rehearse a whole deployment on this machine and throw it away.

    python3 -I deploy/test/drill.py [--keep] [--monitoring] [--offsite]

Starts deploy/compose.yml under its own project name, on localhost-only ports, with Caddy's
private certificate and a mail catcher that requires STARTTLS and a password. Checks HTTPS and
what is public, signs in by email, writes data, backs up, destroys the database and the object
store, restores, checks the data, exercises retention and `upgrade`, then removes every
container, volume, network and image it made. Needs Docker and openssl; standard library only.
With --monitoring, MONITORING=1 as well: every target, dashboard and rule is checked
(../../monitoring/check.py), what the monitoring may reach, and that an alert is mailed.
With --offsite, the encrypted copy of the backups too, in a stand-in bucket on this machine: a
failing upload shows, and the restore starts from the copy alone, the local backups gone.
"""
import base64
import hashlib
import json
import os
import re
import shutil
import ssl
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

DEPLOY = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROJECT = "tracklet-drill"
IMAGE = "tracklet-drill-server"
HTTP, HTTPS, MAIL = 28480, 28443, 28025
URL = f"https://localhost:{HTTPS}"
OWNER = "owner@drill.test"
ALERTS = "alerts@drill.test"
# 127.0.0.1 ports of the monitoring, apart from the development stack's.
PORTS = {"GRAFANA_PORT": 28300, "PROMETHEUS_PORT": 28090, "JAEGER_PORT": 28686,
         "DOZZLE_PORT": 28301}
MONITORING = "--monitoring" in sys.argv
OFFSITE = "--offsite" in sys.argv
BUCKET = "drill-offsite"


def say(text):
    print(f"\n== {text}", flush=True)


def check(condition, what):
    if not condition:
        raise AssertionError(what)
    print(f"  ok  {what}", flush=True)


class Drill:
    def __init__(self, work):
        self.work = work
        self.identity = None
        self.env_file = os.path.join(work, "env")
        self.env = dict(
            os.environ,
            TRACKLET_ENV_FILE=self.env_file,
            TRACKLET_PROJECT=PROJECT,
            TRACKLET_COMPOSE_EXTRA=":".join(
                os.path.join(DEPLOY, "test", name)
                for name in ["compose.drill.yml"]
                + (["compose.drill.monitoring.yml"] if MONITORING else [])
                + (["compose.drill.offsite.yml"] if OFFSITE else [])
            ),
        )
        self.tls = None

    def ctl(self, *args, capture=False, ok=True):
        r = subprocess.run(
            [os.path.join(DEPLOY, "ctl.sh"), *args],
            env=self.env,
            text=True,
            stdout=subprocess.PIPE if capture else None,
        )
        if ok and r.returncode != 0:
            raise AssertionError(f"ctl.sh {' '.join(args)} failed ({r.returncode})")
        return r.stdout.strip() if capture else r.returncode

    def setting(self, key):
        with open(self.env_file) as f:
            return [l.split("=", 1)[1].strip() for l in f if l.startswith(f"{key}=")][-1]

    def compose(self, *args, capture=True):
        return self.ctl("compose", *args, capture=capture)

    # -- setup -------------------------------------------------------------------------------
    def certificates(self):
        certs = os.path.join(self.work, "certs")
        os.makedirs(certs)
        os.chmod(self.work, 0o755)

        def openssl(*args):
            subprocess.run(["openssl", *args], cwd=certs, check=True, capture_output=True)

        openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
                "-subj", "/CN=drill mail CA", "-keyout", "ca.key", "-out", "ca.pem")
        openssl("req", "-newkey", "rsa:2048", "-nodes", "-subj", "/CN=mailpit",
                "-keyout", "key.pem", "-out", "csr.pem")
        with open(os.path.join(certs, "ext"), "w") as f:
            f.write("subjectAltName=DNS:mailpit\nextendedKeyUsage=serverAuth\n"
                    "basicConstraints=CA:FALSE\n")
        openssl("x509", "-req", "-in", "csr.pem", "-CA", "ca.pem", "-CAkey", "ca.key",
                "-CAcreateserial", "-days", "2", "-extfile", "ext", "-out", "cert.pem")
        for name in os.listdir(certs):
            os.chmod(os.path.join(certs, name), 0o644)
        return certs

    def settings(self):
        certs = self.certificates()
        self.ctl("init", "localhost", OWNER)
        password = hashlib.sha256(os.urandom(32)).hexdigest()[:24]
        values = {
            "CADDY_TLS": "'tls internal'",
            "BIND_ADDRESS": "127.0.0.1",
            "HTTP_PORT": HTTP,
            "HTTPS_PORT": HTTPS,
            "PUBLIC_URL": URL,
            "SMTP_HOST": "mailpit",
            "SMTP_PORT": 1025,
            "SMTP_TLS": "starttls",
            "SMTP_USERNAME": "tracklet",
            "SMTP_PASSWORD": password,
            "SMTP_FROM": "'Tracklet <no-reply@drill.test>'",
            "SMTP_CA_FILE": "/certs/ca.pem",
            "BACKUP_DIR": os.path.join(self.work, "backups"),
            "TRACKLET_IMAGE": IMAGE,
            "DRILL_SMTP_AUTH": f"tracklet:{password}",
            "DRILL_CERTS": certs,
            "DRILL_MAILPIT_PORT": MAIL,
            # With Temporal and the worker, as a deployment with integrations runs.
            "TEMPORAL": 1,
        }
        if MONITORING:
            values.update(PORTS)
            values.update({
                "MONITORING": 1,
                "GRAFANA_DOMAIN": "grafana.localhost",
                "ALERT_EMAIL": ALERTS,
                "MONITORING_SUBNET": "172.30.98.0/24",
                "MONITORING_GATEWAY": "172.30.98.1",
            })
        if OFFSITE:
            values.update({
                "OFFSITE_S3_ENDPOINT": "http://offsite-store:9000",
                "OFFSITE_S3_BUCKET": BUCKET,
                "OFFSITE_S3_REGION": "fr-par",
                "OFFSITE_S3_ACCESS_KEY": "drilloffsite",
                "OFFSITE_S3_SECRET_KEY": hashlib.sha256(os.urandom(32)).hexdigest()[:32],
                "OFFSITE_AGE_RECIPIENT": self.age_key(),
                "OFFSITE_PROVIDER": "'The Drill Store'",
                "SUPPORT_EMAIL": OWNER,
            })
        with open(self.env_file) as f:
            kept = [l for l in f if l.split("=")[0] not in values]
        with open(self.env_file, "w") as f:
            f.writelines(kept)
            f.writelines(f"{k}={v}\n" for k, v in values.items())
        check(os.stat(self.env_file).st_mode & 0o077 == 0, "the settings file is private")

    # -- the copy elsewhere ------------------------------------------------------------------
    def age_key(self):
        """A key pair for the rehearsal: the private half stays here, as on a person's machine."""
        image = f"{IMAGE}-backup:keys"
        subprocess.run(["docker", "build", "-q", "-t", image, os.path.join(DEPLOY, "backup")],
                       check=True, capture_output=True)
        key = subprocess.run(["docker", "run", "--rm", image, "age-keygen", "-pq"], check=True,
                             capture_output=True, text=True).stdout
        self.identity = os.path.join(self.work, "age.key")
        with open(self.identity, "w") as f:
            f.write(key)
        return re.search(r"age1pq1[0-9a-z]+", key).group()

    def in_backup(self, script, *options):
        """Run `script` in a new backup container, with the store of the copies as `offsite`."""
        prelude = ('export AWS_ACCESS_KEY_ID=$OFFSITE_S3_ACCESS_KEY '
                   'AWS_SECRET_ACCESS_KEY=$OFFSITE_S3_SECRET_KEY; '
                   'offsite() { aws --endpoint-url "$OFFSITE_S3_ENDPOINT" "$@"; }; ')
        return self.compose("run", "--rm", "--no-deps", "-T", *options, "backup", "bash",
                            "-euo", "pipefail", "-c", prelude + script)

    def offsite_failing(self):
        say("off-site: there is no bucket yet, and that shows")
        check(self.health("server") == "healthy", "`up` succeeded all the same")
        for _ in range(30):
            logs = self.compose("logs", "backup")
            if "OFF-SITE UPLOAD FAILED" in logs:
                break
            time.sleep(2)
        check("OFF-SITE UPLOAD FAILED" in logs, "the log says the upload failed")
        check(self.setting("OFFSITE_S3_SECRET_KEY") not in logs, "without the secret key")
        check(self.health("backup") != "healthy", "and the service is not healthy")
        # As the provider's bucket: versioned, with object lock and no default retention.
        self.in_backup(f"offsite s3api create-bucket --bucket {BUCKET} "
                       "--object-lock-enabled-for-bucket >/dev/null")

    def offsite_sent(self, name):
        say("off-site: the copy")
        keys = self.in_backup(f"offsite s3api list-objects-v2 --bucket {BUCKET} "
                              "--query 'Contents[].Key' --output text")
        check(f"backups/{name}.tar.age" in keys.split(), f"backup {name} is in the other store")
        head = self.in_backup(f"offsite s3 cp s3://{BUCKET}/backups/{name}.tar.age /tmp/copy "
                              "--only-show-errors; head -n 2 /tmp/copy")
        check(head.startswith("age-encryption.org/v1") and "-> mlkem768x25519 " in head,
              "encrypted to the post-quantum public key")
        for _ in range(90):
            if self.health("backup") == "healthy":
                break
            time.sleep(2)
        check(self.health("backup") == "healthy", "and the service is healthy again")
        status, page = self.request("GET", "/privacy")
        check(status == 200 and b"stored with The Drill Store" in page,
              "the privacy page names who keeps the copies")

    def offsite_recover(self, name):
        say("off-site: the local backups are gone too; take the copy back")
        self.compose("stop", "backup")
        self.in_backup("rm -rf /backups/[0-9]* /backups/.offsite-sent")
        # Only here does the private key meet the copy.
        found = self.in_backup(
            f"mkdir /tmp/restore; offsite s3 cp s3://{BUCKET}/backups/{name}.tar.age - "
            "| age -d -i /run/age.key | tar -xf - -C /tmp/restore; "
            f"cp -a /tmp/restore/{name} /backups/; cat /tmp/restore/env",
            "-v", f"{self.identity}:/run/age.key:ro")
        for key in ("POSTGRES_PASSWORD", "SECRET_KEY"):
            check(f"{key}={self.setting(key)}" in found.splitlines(),
                  f"with the settings file ({key})")

    def trust_caddy(self):
        root = os.path.join(self.work, "caddy-root.crt")
        for _ in range(30):
            r = self.ctl("compose", "cp",
                         "caddy:/data/caddy/pki/authorities/local/root.crt", root, ok=False)
            if r == 0:
                break
            time.sleep(1)
        self.tls = ssl.create_default_context(cafile=root)

    # -- HTTP --------------------------------------------------------------------------------
    def request(self, method, url, body=None, token=None, raw=None, content_type=None):
        headers = {}
        data = raw
        if content_type:
            headers["content-type"] = content_type
        if body is not None:
            data = json.dumps(body).encode()
            headers["content-type"] = "application/json"
        if token:
            headers["authorization"] = f"Bearer {token}"
        if url.startswith("/"):
            url = URL + url
        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        try:
            with urllib.request.urlopen(req, context=self.tls, timeout=20) as r:
                status, payload = r.status, r.read()
        except urllib.error.HTTPError as e:
            status, payload = e.code, e.read()
        try:
            return status, json.loads(payload)
        except ValueError:
            return status, payload

    def mails(self):
        with urllib.request.urlopen(f"http://127.0.0.1:{MAIL}/api/v1/messages", timeout=10) as r:
            return json.load(r)["messages"]

    def mail_to(self, address, seen):
        for _ in range(100):
            for m in self.mails():
                if m["ID"] not in seen and m["To"][0]["Address"] == address:
                    seen.add(m["ID"])
                    url = f"http://127.0.0.1:{MAIL}/api/v1/message/{m['ID']}"
                    with urllib.request.urlopen(url, timeout=10) as r:
                        return json.load(r)
            time.sleep(0.2)
        raise AssertionError(f"no mail for {address}")

    def sign_in(self, seen, by="code"):
        status, answer = self.request("POST", "/auth/magic-link", {"email": OWNER})
        check(status == 200 and answer == {"sent": True}, "a sign-in mail is accepted")
        mail = self.mail_to(OWNER, seen)
        if by == "code":
            code = re.search(r"\b[2-9A-HJ-NP-Z]{4}-[2-9A-HJ-NP-Z]{4}\b", mail["Text"]).group()
            body = {"email": OWNER, "code": code}
        else:
            check(f"{URL}/auth/open#ml_" in mail["Text"], "the mail links to the public address")
            token = re.search(r"/auth/open#(ml_[A-Za-z0-9_-]+)", mail["Text"]).group(1)
            body = {"token": token}
        status, session = self.request("POST", "/auth/verify", body)
        check(status == 200, f"signed in by {by}")
        status, _ = self.request("POST", "/auth/verify", body)
        check(status == 400, f"the {by} works once")
        return session["session_token"]

    # -- data --------------------------------------------------------------------------------
    def create_issue(self, token, ws, title):
        status, issue = self.request(
            "POST", "/api/v1/issues", {"workspace": ws, "team": "GEN", "title": title}, token)
        check(status == 200, f"issue '{title}' created ({status} {issue if status != 200 else ''})")
        return issue

    def titles(self, token, ws):
        status, found = self.request("GET", f"/api/v1/issues?workspace={ws}", token=token)
        check(status == 200, "issues are listed")
        return {i["title"] for i in (found["issues"] if isinstance(found, dict) else found)}

    def upload(self, token, ws, issue_id, content):
        status, slot = self.request("POST", "/api/attachments/presign", {
            "workspace": ws, "issue_id": issue_id, "filename": "note.txt",
            "size": len(content), "content_type": "text/plain"}, token)
        check(status == 200 and slot["url"].startswith(URL + "/api/attachments/upload?"),
              "upload links name the public address")
        status, _ = self.request("PUT", slot["url"], raw=content,
                                 content_type="text/plain")
        check(status == 200, "a file is uploaded through the proxy")
        return slot["s3_key"]

    def stored(self, key):
        """The stored bytes of `key`, or None."""
        script = ('. /usr/local/lib/tracklet-backup.sh; '
                  's3 s3 cp "s3://$BUCKET/$1" - 2>/dev/null')
        r = subprocess.run(
            [os.path.join(DEPLOY, "ctl.sh"), "compose", "run", "--rm", "--no-deps", "-T",
             "backup", "bash", "-c", script, "_", key],
            env=self.env, capture_output=True)
        return r.stdout if r.returncode == 0 else None

    def sql(self, query):
        return self.compose("exec", "-T", "postgres", "psql", "-U", "tracklet", "-d",
                            "tracklet", "-tAc", query)

    def health(self, service):
        return self.compose("ps", service, "--format", "{{.Health}}")

    def background(self, when):
        """Temporal and the worker run, apart from the product's database."""
        for _ in range(60):
            if self.health("worker") == "healthy":
                break
            time.sleep(2)
        check(self.health("temporal") == "healthy" and self.health("worker") == "healthy",
              f"Temporal and the worker are healthy {when}")
        for _ in range(30):
            if self.sql("SELECT count(*) FROM service_heartbeats WHERE name = 'worker' "
                        "AND seen_at > now() - interval '1 minute'") == "1":
                break
            time.sleep(2)
        check(self.sql("SELECT count(*) FROM service_heartbeats") == "1",
              "the worker says it is alive")
        r = subprocess.run(
            [os.path.join(DEPLOY, "ctl.sh"), "compose", "exec", "-T", "-e",
             f"PGPASSWORD={self.setting('TEMPORAL_DB_PASSWORD')}", "postgres", "psql", "-h",
             "127.0.0.1", "-U", "temporal", "-d", "tracklet", "-c", "SELECT 1"],
            env=self.env, capture_output=True, text=True)
        check(r.returncode != 0 and "permission denied" in r.stderr,
              "Temporal's role cannot read the product's database")

    # -- monitoring --------------------------------------------------------------------------
    def inside(self, service, script, password=None):
        """Run `script` with the shell of a running service."""
        extra = ["-e", f"PGPASSWORD={password}"] if password else []
        return subprocess.run(
            [os.path.join(DEPLOY, "ctl.sh"), "compose", "exec", "-T", *extra, service, "sh", "-c",
             script], env=self.env, capture_output=True, text=True)

    def grafana(self, path):
        login = base64.b64encode(
            f"admin:{self.setting('GRAFANA_ADMIN_PASSWORD')}".encode()).decode()
        request = urllib.request.Request(
            f"http://127.0.0.1:{PORTS['GRAFANA_PORT']}{path}",
            headers={"Authorization": f"Basic {login}"})
        with urllib.request.urlopen(request, timeout=30) as r:
            return json.load(r)

    def monitoring(self, seen):
        say("monitoring: targets, dashboards, rules, logs and traces")
        # Something to measure, and long enough for two scrapes and a rate over a minute.
        for _ in range(40):
            self.request("GET", "/api/web/auth/options")
        time.sleep(100)
        r = subprocess.run(
            [sys.executable, "-I", os.path.join(DEPLOY, "..", "monitoring", "check.py"),
             self.env_file])
        check(r.returncode == 0, "monitoring/check.py passes")

        say("monitoring: from a log line to its trace")
        asked = urllib.parse.urlencode({"query": '{service="server"} |~ "trace_id=[0-9a-f]{32}"',
                                        "limit": 1, "since": "15m"})
        loki = f"/api/datasources/proxy/uid/loki/loki/api/v1/query_range?{asked}"
        lines = [v[1] for s in self.grafana(loki)["data"]["result"] for v in s["values"]]
        check(lines, "a request's log line carries a trace id")
        trace = re.search(r"trace_id=([0-9a-f]{32})", lines[0]).group(1)
        route = re.search(r"route=\"?([^ \"}]+)", lines[0])
        found = self.grafana(f"/api/datasources/proxy/uid/jaeger/api/traces/{trace}")["data"]
        names = {span["operationName"] for t in found for span in t["spans"]}
        check(found and names, f"that id opens its trace: {sorted(names)[:3]}")
        check(not route or any(route.group(1) in name for name in names),
              "and it is the same request")

        say("monitoring: what it may reach")
        grafana = "curl -sk -o /dev/null -w %{http_code} --resolve grafana.localhost:" \
                  f"{HTTPS}:127.0.0.1 https://grafana.localhost:{HTTPS}"
        def code(path):
            return subprocess.run([*grafana.split()[:-1], grafana.split()[-1] + path],
                                  capture_output=True, text=True).stdout
        check(code("/api/health") == "200", "Grafana answers on its own address through Caddy")
        check(code("/api/search") == "401", "and refuses a stranger")
        check(code("/metrics") == "404", "without its metrics")
        password = self.setting("MONITORING_DB_PASSWORD")
        psql = "psql -h 127.0.0.1 -U tracklet_monitor -qAt "
        r = self.inside("postgres", psql + "-d postgres -c 'SELECT count(*) > 0 FROM pg_stat_activity'",
                        password)
        check(r.stdout.strip() == "t", "the monitoring role reads statistics")
        r = self.inside("postgres", psql + "-d tracklet -c 'SELECT count(*) FROM issues'", password)
        check(r.returncode != 0 and "permission denied" in r.stderr,
              "and none of Tracklet's rows")

        def socket(method, path):
            script = (f"exec 3<>/dev/tcp/socket-proxy/2375; printf '{method} {path} HTTP/1.0\\r\\n"
                      "Host: docker\\r\\nContent-Length: 0\\r\\n\\r\\n' >&3; head -n 1 <&3")
            r = subprocess.run(
                [os.path.join(DEPLOY, "ctl.sh"), "compose", "exec", "-T", "alloy", "bash", "-c",
                 script], env=self.env, capture_output=True, text=True)
            return r.stdout.split()[1] if len(r.stdout.split()) > 1 else r.stderr
        caddy = self.compose("ps", "-q", "caddy")
        check(socket("GET", "/containers/json") == "200", "the socket proxy lists containers")
        for method, path in [("POST", "/containers/create"), ("POST", f"/containers/{caddy}/stop"),
                             ("DELETE", f"/containers/{caddy}"),
                             ("GET", f"/containers/{caddy}/export"),
                             ("GET", f"/containers/{caddy}/archive?path=/etc"),
                             ("GET", "/images/json"), ("GET", "/volumes")]:
            answer = socket(method, path)
            check(answer in ("403", "405"), f"and refuses {method} {path[:40]} ({answer})")

        say("monitoring: an alert is mailed")
        self.compose("stop", "nats-exporter")
        found = None
        for _ in range(100):
            for m in self.mails():
                if m["ID"] not in seen and m["To"][0]["Address"] == ALERTS:
                    found = m
            if found:
                break
            time.sleep(5)
        check(found and "target" in found["Subject"].lower(),
              f"a stopped exporter is reported by mail: {found and found['Subject']}")
        seen.add(found["ID"])
        self.compose("start", "nats-exporter")

    # -- the rehearsal -----------------------------------------------------------------------
    def run(self):
        say("settings and first start (builds the images: several minutes the first time)")
        self.settings()
        self.compose("config", "--quiet", capture=False)
        self.ctl("up")
        self.trust_caddy()
        seen = set()

        say("Temporal and the worker")
        self.background("after the first start")
        check(self.setting("TEMPORAL_VERSION"), "the Temporal version that ran is recorded")
        if OFFSITE:
            self.offsite_failing()

        say("HTTPS and what is public")
        check(self.request("GET", "/healthz")[0] == 200, "healthy over HTTPS (verified chain)")
        try:
            urllib.request.urlopen(f"{URL}/healthz", context=ssl.create_default_context(),
                                   timeout=10)
            raise AssertionError("the private certificate was trusted by default")
        except urllib.error.URLError:
            print("  ok  the system does not trust the rehearsal certificate")

        class NoRedirect(urllib.request.HTTPRedirectHandler):
            def redirect_request(self, *args):
                return None

        try:
            urllib.request.build_opener(NoRedirect).open(
                f"http://localhost:{HTTP}/healthz", timeout=10)
            raise AssertionError("plain HTTP answered")
        except urllib.error.HTTPError as e:
            check(e.code == 308 and e.headers["location"].startswith("https://"),
                  "plain HTTP redirects to HTTPS")
        check(self.request("GET", "/metrics")[0] == 404, "metrics are not public")
        check(self.request("POST", "/auth/dev-login", {"email": OWNER})[0] == 404,
              "no development sign-in")
        status, _ = self.request("GET", "/tracklet-files/anything")
        check(status == 404, "unsigned requests do not reach the object store")
        published = {}
        for line in self.compose("ps", "--format", "json").splitlines():
            row = json.loads(line)
            for p in row.get("Publishers") or []:
                if p.get("PublishedPort"):
                    published.setdefault(row["Service"], set()).add(
                        (p["URL"], p["TargetPort"]))
        expected = {"caddy", "mailpit"}
        if MONITORING:
            expected |= {"grafana", "prometheus", "jaeger", "dozzle"}
        check(set(published) == expected,
              f"only the proxy (and the rehearsal mail catcher) publish ports: {published}")
        check({t for _, t in published["caddy"]} == {80, 443}, "the proxy publishes 80 and 443")
        check(all(u == "127.0.0.1" for s in published.values() for u, _ in s),
              "everything stays on this machine")

        say("email sign-in over STARTTLS with a password")
        self.ctl("test-email", "operator@drill.test")
        self.mail_to("operator@drill.test", seen)
        check(True, "ctl.sh test-email delivers")
        status, answer = self.request("POST", "/auth/magic-link",
                                      {"email": "stranger@elsewhere.test"})
        check(status == 200 and answer == {"sent": True}, "a stranger gets the same answer")
        token = self.sign_in(seen, "code")
        self.sign_in(seen, "link")
        check(not any(m["To"][0]["Address"] == "stranger@elsewhere.test" for m in self.mails()),
              "and no mail")

        say("data")
        status, ws = self.request("POST", "/workspaces", {
            "name": "Drill", "slug": "drill", "team_name": "General", "team_key": "GEN"}, token)
        check(status == 200, "workspace created")
        ws = ws["id"]
        first = self.create_issue(token, ws, "kept by the backup")
        issue_id = first.get("id") or first["issue"]["id"]
        kept_file = b"in the backup\n"
        kept_key = self.upload(token, ws, issue_id, kept_file)

        say("snapshots through the proxy")
        # They are written when the server starts and every ten minutes after.
        self.compose("restart", "server", capture=False)
        schema = self.compose("run", "--rm", "--no-deps", "-T", "server", "--schema-hash")
        manifest = None
        for _ in range(60):
            status, answer = self.request(
                "GET", f"/sync/snapshots?workspace={ws}&schema={schema}", token=token)
            if status == 200 and answer["groups"]:
                manifest = answer["groups"]
                break
            time.sleep(1)
        check(manifest, "the server wrote snapshots to the object store")
        link = manifest[0]["url"]
        check(link.startswith(URL + "/tracklet-files/"), "their links name the public address")
        status, content = self.request("GET", link)
        check(status == 200 and len(content) > 0, "a signed link downloads through the proxy")
        status, _ = self.request("GET", link.split("?")[0])
        check(status == 404, "the same object without its signature is not served")

        say("backup")
        for _ in range(60):
            if self.compose("ps", "backup", "--format", "{{.Health}}") != "starting":
                break
            time.sleep(2)
        name = self.ctl("backup", capture=True).splitlines()[-1]
        backup = os.path.join(self.work, "backups", name)
        check(os.path.isfile(os.path.join(backup, "manifest.txt")), f"backup {name} is complete")
        check(os.path.isfile(os.path.join(backup, "objects", kept_key)), "with the uploaded file")
        for dump in ("temporal.dump", "temporal_visibility.dump"):
            check(os.path.isfile(os.path.join(backup, dump)), f"and {dump}")
        listed = self.ctl("backups", capture=True)
        check(name in listed, "ctl.sh backups lists it")
        scheduled = [l for l in listed.splitlines() if l.startswith("created=")]
        check(len(scheduled) >= 2, "the backup service took one on its own too")
        cursor = int(self.sql("SELECT last_sync_id FROM workspace_sync_state"))
        self.create_issue(token, ws, "written after the backup")

        if OFFSITE:
            self.offsite_sent(name)

        say("disaster: database and object store destroyed")
        if OFFSITE:
            self.offsite_recover(name)
        self.compose("down", capture=False)
        for volume in ("pgdata", "storage"):
            subprocess.run(["docker", "volume", "rm", f"{PROJECT}_{volume}"], check=True,
                           capture_output=True)
        self.ctl("up")
        self.trust_caddy()
        check(self.request("GET", "/me", token=token)[0] == 401, "the fresh server is empty")

        say("restore")
        said = self.ctl("restore", name, "--yes", capture=True)
        check("connections will sync again" in said, "syncs are restarted after a restore")
        self.trust_caddy()
        self.background("after the restore")
        check(self.request("GET", "/me", token=token)[0] == 200, "sessions are back")
        check(self.titles(token, ws) == {"kept by the backup"}, "the data of the backup is back")
        check(self.stored(kept_key) == kept_file, "the file is back, byte for byte")
        floor = int(self.sql("SELECT min_retained_sync_id FROM workspace_sync_state"))
        check(floor >= cursor + 1_000_000, "clients are told to load the workspace afresh")
        self.create_issue(token, ws, "written after the restore")
        check(len(self.titles(token, ws)) == 2, "writing works after the restore")
        self.sign_in(seen, "code")

        if MONITORING:
            self.monitoring(seen)

        say("retention")
        old = ["20200101T000000Z", "20200102T000000Z", "20200103T000000Z"]
        for stamp in old:
            # Made by the backup container: the directory belongs to it.
            self.compose("run", "--rm", "--no-deps", "-T", "backup", "bash", "-c",
                         f"mkdir -p /backups/{stamp}/objects && "
                         f"echo created={stamp} > /backups/{stamp}/manifest.txt")
        latest = self.ctl("backup", capture=True).splitlines()[-1]
        left = {n for n in os.listdir(os.path.join(self.work, "backups")) if n[0] != "."}
        check(not left & set(old), "backups past retention are deleted")
        check({name, latest} <= left, "recent ones stay")

        say("upgrade, and back")
        before = self.setting("TRACKLET_VERSION")
        time.sleep(1)  # versions outside a git checkout are timestamps
        said = self.ctl("upgrade", capture=True)
        self.trust_caddy()
        check(self.setting("TRACKLET_VERSION") != before, "a new version runs")
        check(self.titles(token, ws) >= {"kept by the backup"}, "data survives an upgrade")
        self.background("after the upgrade")
        saved = re.search(r"backup before the upgrade: (\S+)", said).group(1)
        check(f"ctl.sh restore {saved} --version {before}" in said, "the way back is printed")
        check(self.ctl("restore", saved, "--version", "never-built", "--yes", ok=False) != 0,
              "a version without an image is refused")
        self.ctl("restore", saved, "--version", before, "--yes")
        self.trust_caddy()
        check(self.setting("TRACKLET_VERSION") == before, "the old version runs again")
        check(self.titles(token, ws) >= {"kept by the backup"}, "with its data")
        status, _ = self.request("POST", "/auth/sign-out", token=token)
        check(status == 200 and self.request("GET", "/me", token=token)[0] == 401, "sign-out")

    def remove(self):
        say("removing the rehearsal")
        if os.path.isfile(self.env_file):
            self.ctl("compose", "down", "--volumes", "--remove-orphans", ok=False)
            # Root-owned files of the backup container.
            self.ctl("compose", "run", "--rm", "--no-deps", "-T", "backup", "bash", "-c",
                     "rm -rf /backups/* /backups/.[!.]*", ok=False)
            self.ctl("compose", "down", "--volumes", "--remove-orphans", ok=False)
        images = subprocess.run(
            ["docker", "image", "ls", "--format", "{{.Repository}}:{{.Tag}}"],
            capture_output=True, text=True).stdout.split()
        for image in images:
            if image.split(":")[0] in (IMAGE, f"{IMAGE}-backup"):
                subprocess.run(["docker", "image", "rm", image], capture_output=True)
        shutil.rmtree(self.work, ignore_errors=True)


def main():
    # The real path: Docker Desktop shares /private/var, not the /var symlink to it.
    work = os.path.realpath(tempfile.mkdtemp(prefix="tracklet-drill-"))
    drill = Drill(work)
    keep = "--keep" in sys.argv
    try:
        drill.run()
        say("the rehearsal passed")
    except BaseException:
        if os.path.isfile(drill.env_file):
            drill.ctl("compose", "ps", ok=False)
            drill.ctl("compose", "logs", "--tail=60", "server", "caddy", "backup", "temporal",
                      "worker", ok=False)
            if MONITORING:
                drill.ctl("compose", "logs", "--tail=25", "prometheus", "grafana", "loki", "alloy",
                          "cadvisor", "node-exporter", "postgres-exporter", "otel-collector",
                          "jaeger", "socket-proxy", "dozzle", ok=False)
        raise
    finally:
        if keep:
            print(f"kept: project {PROJECT}, settings {drill.env_file}")
        else:
            drill.remove()


if __name__ == "__main__":
    main()
