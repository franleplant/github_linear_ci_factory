#!/usr/bin/env python3
"""Runs Plumbline on three machines the way docs/OPERATE.md recommends, and loses one of them.

Each machine is a set of containers: a Postgres, a node of Garage for files, and a server. While
people work, the machine with the leading Postgres is gone from one moment to the next, disks and
all. Then the next Postgres is promoted, which Patroni or a rented service would do by itself, and
everything that was answered has to be there. Needs Docker and the image `plumbline`, and takes about
a minute. It removes what it made.
"""

import base64
import shutil
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

from try_install import SETTINGS, TOP, Working, ask, check, once

NAME = "plumbline-loss"
SERVER = f"""
    image: plumbline
    environment:
      DATABASE_URL: postgres://plumbline:pw@database1,database2,database3/plumbline?target_session_attrs=read-write
      PUBLIC_URL: http://localhost
      SECRETS_KEY: {SETTINGS["SECRETS_KEY"]}
      S3_BUCKET: plumbline
      AWS_REGION: garage
      AWS_ACCESS_KEY_ID: GK{"1b" * 12}
      AWS_SECRET_ACCESS_KEY: {"2c" * 32}
      # The node of Garage on the same machine, so that they are lost together.
      S3_ENDPOINT: http://files%d:3900
    networks: {{ default: {{ aliases: [server] }} }}
"""
STANDBY = """
    image: postgres:16-bookworm
    user: postgres
    environment: { PGPASSWORD: pw }
    # Follows whichever of the others leads, now and after a loss.
    command:
      - bash
      - -c
      - >-
        rm -rf /tmp/data && pg_basebackup -h database1 -U plumbline -D /tmp/data -X stream &&
        chmod 700 /tmp/data && touch /tmp/data/standby.signal &&
        exec postgres -D /tmp/data -c listen_addresses='*' -c primary_conninfo="host=database1,database2,database3
        user=plumbline password=pw dbname=plumbline target_session_attrs=read-write application_name=%s"
"""
FILES = """
    image: dxflrs/garage:v2.1.0
    volumes: ["./garage.toml:/etc/garage.toml:ro"]
"""
COMPOSE = f"""
services:
  database1:
    image: postgres:16-bookworm
    environment: {{ POSTGRES_USER: plumbline, POSTGRES_PASSWORD: pw }}
    volumes: ["./allow.sh:/docker-entrypoint-initdb.d/allow.sh:ro"]
  database2:{STANDBY % "two"}
  database3:{STANDBY % "three"}
  files1:{FILES}
  files2:{FILES}
  files3:{FILES}
  server1:{SERVER % 1}
  server2:{SERVER % 2}
  proxy:
    image: caddy:2
    environment: {{ PUBLIC_URL: "http://localhost" }}
    ports: ["{SETTINGS["HTTP_PORT"]}:80"]
    volumes: ["{TOP}/deploy/Caddyfile:/etc/caddy/Caddyfile:ro"]
"""
GARAGE = f"""
metadata_dir = "/var/lib/garage/meta"
data_dir = "/var/lib/garage/data"
replication_factor = 3
rpc_bind_addr = "0.0.0.0:3901"
rpc_secret = "{"4d" * 32}"
[s3_api]
s3_region = "garage"
api_bind_addr = "0.0.0.0:3900"
"""


class Machines:
    def __init__(self, folder: Path):
        self.folder = folder
        (folder / "compose.yaml").write_text(COMPOSE)
        (folder / "garage.toml").write_text(GARAGE)
        (folder / "allow.sh").write_text('echo "host replication all all scram-sha-256" >> "$PGDATA/pg_hba.conf"\n')

    def compose(self, *args: str, must: bool = True) -> str:
        command = ["docker", "compose", "-p", NAME, "-f", str(self.folder / "compose.yaml"), *args]
        done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        if must and done.returncode:
            sys.exit(f"{' '.join(args)} failed:\n{done.stdout}\n{done.stderr}")
        return done.stdout.strip()

    def sql(self, machine: int, text: str, must: bool = True) -> str:
        where = ["-h", "/var/run/postgresql", "-U", "plumbline", "-d", "plumbline"]
        return self.compose("exec", "-T", f"database{machine}", "psql", *where, "-Atc", text, must=must)

    def garage(self, machine: int, *args: str) -> str:
        return self.compose("exec", "-T", f"files{machine}", "/garage", *args)

    def until(self, what: str, done) -> None:
        for _ in range(120):
            if done():
                return
            time.sleep(0.5)
        sys.exit(f"Waited a minute until {what}.\n{self.compose('logs', '--tail', '30', must=False)}")

    def start(self) -> None:
        self.compose("up", "-d", "database1", "files1", "files2", "files3")
        # The first start of Postgres is only for itself, and not reachable from outside.
        reach = ["exec", "-T", "database1", "pg_isready", "-h", "database1", "-U", "plumbline"]
        self.until("Postgres is there", lambda: "accepting" in self.compose(*reach, must=False))
        self.compose("up", "-d", "database2", "database3")
        following = "select count(*) from pg_stat_replication where state = 'streaming'"
        self.until("two others follow it", lambda: self.sql(1, following, must=False) == "2")
        self.sql(1, "alter system set synchronous_standby_names = 'ANY 1 (two, three)'")
        self.sql(1, "select pg_reload_conf()")

        ids = [self.garage(n, "node", "id", "-q") for n in (1, 2, 3)]
        for n, one in enumerate(ids, 1):
            address = f"{one.split('@')[0]}@{self.address(f'files{n}')}:3901"
            self.garage(1, "node", "connect", address)
        for n, one in enumerate(ids, 1):
            self.garage(1, "layout", "assign", one.split("@")[0], "-z", f"machine{n}", "-c", "1G")
        self.garage(1, "layout", "apply", "--version", "1")
        self.garage(1, "key", "import", "--yes", "-n", "plumbline", "GK" + "1b" * 12, "2c" * 32)
        self.garage(1, "bucket", "create", "plumbline")
        self.garage(1, "bucket", "allow", "--read", "--write", "plumbline", "--key", "plumbline")

    def address(self, service: str) -> str:
        shown = "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}"
        return subprocess.check_output(["docker", "inspect", "-f", shown, f"{NAME}-{service}-1"], text=True).strip()

    def servers(self) -> str:
        """Starts both with the same keys, and returns the owner's access token."""
        token = self.compose("run", "--rm", "-T", "server1", "init", "--org", "try", "--owner", "Owner").splitlines()[-1]
        self.compose("up", "-d", "--wait", "server1")
        self.compose("create", "server2")
        for key in ("signing-key", "ssh-host-key"):
            at = f"/var/lib/plumbline/plumbline-files/{key}"
            pipe = f"docker cp -a {NAME}-server1-1:{at} - | docker cp -a - {NAME}-server2-1:{Path(at).parent}"
            subprocess.run(["bash", "-o", "pipefail", "-c", pipe], check=True, stderr=subprocess.DEVNULL)
        self.compose("up", "-d", "--wait", "server2", "proxy")
        return token


def keep(token: str, text: str) -> str:
    file = ask(token, "files.put", {"name": "a.txt", "base64": base64.b64encode(text.encode()).decode()})
    return file["id"]


def main() -> None:
    folder = Path(tempfile.mkdtemp(prefix="plumbline-loss-"))
    m = Machines(folder)
    try:
        print("== Starting three machines")
        m.compose("down", "--volumes")
        m.start()
        token = m.servers()
        ask(token, "access.create_team", {"name": "Core", "handle": "core"})
        kept: dict[str, str] = {}
        over = threading.Event()

        def files() -> None:
            n = 0
            while not over.is_set():
                n += 1
                text = f"file {n} " + "x" * 5000
                try:
                    kept[keep(token, text)] = text
                except OSError:
                    pass
                time.sleep(0.02)

        keeper = threading.Thread(target=files)
        keeper.start()
        with Working(token, "loss") as w:
            print("== Losing the first machine, with its disks")
            before = len(w.made), len(kept)
            subprocess.run(["docker", "rm", "-f", "-v", *(f"{NAME}-{s}1-1" for s in ("database", "files", "server"))], check=True, stdout=subprocess.DEVNULL)
            start = time.monotonic()
            # The one that has more, because a commit counts once either has it.
            has = {n: m.sql(n, "select pg_last_wal_receive_lsn() - '0/0'::pg_lsn") for n in (2, 3)}
            leads = max(has, key=lambda n: int(has[n]))
            m.sql(leads, "select pg_promote()")
            other = {2: "three", 3: "two"}[leads]
            m.sql(leads, f"alter system set synchronous_standby_names = 'ANY 1 ({other})'")
            m.sql(leads, "select pg_reload_conf()")
            at_loss = len(w.made)
            m.until("work goes on", lambda: len(w.made) > at_loss + 20)
            print(f"  work went on after {time.monotonic() - start:.0f} s")
        over.set()
        keeper.join()
        check(f"tickets and files were saved before ({before[0]} and {before[1]})", min(before) > 10)
        check("every ticket that was answered is there, once", once(w.made, token))

        def is_there(file: str) -> bool:
            return base64.b64decode(ask(token, "files.get", {"file": file})["base64"]).decode() == kept[file]

        check(f"every file that was answered is there ({len(kept)})", all(map(is_there, kept)))
        check("files are kept with two machines left", len(kept) > before[1])
    finally:
        m.compose("down", "--volumes", must=False)
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main()
