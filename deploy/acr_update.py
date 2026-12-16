"""Single-host SQLite deployment. Run via inkwell-acr.service."""
import fcntl
import os
import re
import shutil
import sqlite3
import subprocess
import tempfile
import time
from contextlib import closing
from pathlib import Path

STATE = Path("/var/lib/inkwell-acr")
FILE = "/etc/inkwell-acr/compose.production.yml"
LEGACY = ["dockpanel-git-inkwell-backend", "dockpanel-git-inkwell-frontend"]
SERVICES = ("backend", "frontend")


def run(*args, timeout=180, **env):
    return subprocess.check_output(args, env={**os.environ, **env},
                                   text=True, timeout=timeout).strip()


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def guard():
    mem = re.search(r"MemAvailable:\s+(\d+)", Path("/proc/meminfo").read_text())
    io = re.search(r"full avg10=([\d.]+)", Path("/proc/pressure/io").read_text())
    require(mem and int(mem[1]) >= 393216 and os.getloadavg()[0] < 2
            and io and float(io[1]) < 10 and shutil.disk_usage("/var/lib/docker").free >= 6*2**30,
            "Resource pressure, deferring deployment")


def pair(prefix):
    marker = prefix + "/inkwell-backend:production-pair"
    run("docker", "pull", "--platform", "linux/amd64", marker)
    value = run("docker", "image", "inspect", "-f",
                '{{index .Config.Labels "inkwell.pair"}}', marker)
    require(re.fullmatch(r"[0-9a-f]{40}( sha256:[0-9a-f]{64}){2}", value), "Bad release")
    return value


def stage(prefix, target):
    sha, *ids = target.split()
    for name, expected in zip(SERVICES, ids):
        guard()
        image = f"inkwell-{name}:{sha}"
        remote = f"{prefix}/{image}"
        run("docker", "pull", "--platform", "linux/amd64", remote, timeout=900)
        pinned = f"{prefix}/inkwell-{name}@{expected}"
        digests = run("docker", "image", "inspect", "-f",
                      '{{range .RepoDigests}}{{println .}}{{end}}', remote)
        require(pinned in digests.splitlines(), f"Unexpected {name} manifest")
        run("docker", "tag", pinned, f"localhost/{image}")


def backup(data):
    db = data / "inkwell.db"
    require(db.is_file() and db.stat().st_size > 0, "Missing existing inkwell.db")
    dest = STATE / f"backup-{time.time_ns()}.db"
    require(shutil.disk_usage(STATE).free > db.stat().st_size + 2**30, "Backup disk full")
    with closing(sqlite3.connect(db.as_uri()+"?mode=ro", uri=True)) as src:
        src.execute("SELECT 1 FROM site_visits LIMIT 1")
        require(src.execute("SELECT 1 FROM users WHERE role='admin' LIMIT 1").fetchone(),
                "Missing existing administrator")
        with closing(sqlite3.connect(dest)) as dst:
            src.backup(dst, pages=256)
            require(dst.execute("PRAGMA quick_check").fetchall() == [("ok",)], "Bad backup")
    print("Verified backup", dest, flush=True)
    return dest


def rehearse(snapshot, sha, fallback):
    # Old SQLx binaries can reject a database with newer migrations.
    with tempfile.TemporaryDirectory(dir=STATE) as tmp:
        db = Path(tmp) / "inkwell.db"
        shutil.copyfile(snapshot, db)
        os.chown(tmp, 10001, -1)
        os.chown(db, 10001, -1)
        run("docker", "run", "--rm", "--pull=never", "--network=none",
            "--memory=128m", "-v", tmp + ":/app/data", "localhost/inkwell-backend:" + sha,
            "inkwell", "migrate")
        with closing(sqlite3.connect(db)) as conn:
            require(conn.execute("PRAGMA quick_check").fetchall() == [("ok",)], "Bad migration")
        if os.getenv("FIRST_SWITCH") != sha and os.getenv("MIGRATION_SHA") != sha:
            require(schema(snapshot) == schema(db), "Review migration and set MIGRATION_SHA")
        if fallback:
            require(re.fullmatch("[a-f0-9]{40}", fallback), "Invalid fallback SHA")
            run("docker", "image", "inspect", "-f", "{{.Id}}",
                "localhost/inkwell-frontend:" + fallback)
            run("docker", "run", "--rm", "--pull=never", "--network=none",
                "--memory=128m", "-v", tmp + ":/app/data",
                "localhost/inkwell-backend:" + fallback, "inkwell", "migrate")


def schema(path):
    with closing(sqlite3.connect(path)) as conn:
        return conn.execute("SELECT version, checksum FROM _sqlx_migrations ORDER BY version").fetchall()


def compose(sha, *args):
    return run("docker", "compose", "--env-file", "/dev/null", "-p", "inkwell-acr",
               "-f", FILE, *args, VERSION=sha, timeout=300)


def health():
    for path in ("/healthz", "/"):
        run("curl", "-fsS", "--retry", "2", "--max-time", "10",
            os.environ["SITE_URL"] + path, "-o", "/dev/null")


def start(sha):
    for service in ("inkwell", "frontend"):
        compose(sha, "up", "-d", "--no-deps", "--no-build", "--pull", "never",
                "--wait", "--wait-timeout", "90", service)
    health()


def switch(target, previous, fallback=""):
    sha = target.split()[0]
    pending = STATE / "pending"
    pending.write_text(target)
    try:
        if not previous:
            run("docker", "stop", *reversed(LEGACY))
        start(sha)
    except Exception:
        print("Switch failed, restoring previous containers. Check pending.", flush=True)
        if previous:
            start(previous.split()[0])
        elif fallback and not set(run("docker", "ps", "--format", "{{.Names}}").splitlines()).intersection(LEGACY):
            start(fallback)
        else:
            compose(sha, "down")
            run("docker", "start", *LEGACY)
            health()
        raise
    if previous:
        (STATE / "previous").write_text(previous)
    pending.replace(STATE / "current")


def cleanup(previous):
    # Only remove tags recorded by this updater. Never prune Docker globally.
    for item in sorted(STATE.glob("backup-*.db"))[:-5]:
        item.unlink()
    if not previous:
        return
    keep = {previous.split()[0], (STATE / "current").read_text().split()[0]}
    for item in STATE.glob("managed-*"):
        sha = item.name[8:]
        if sha in keep or not re.fullmatch("[a-f0-9]{40}", sha):
            continue
        for name in SERVICES:
            for prefix in ("localhost", os.environ["REGISTRY_PREFIX"]):
                ref = f"{prefix}/inkwell-{name}:{sha}"
                if subprocess.call(["docker", "image", "inspect", ref], stdout=subprocess.DEVNULL) == 0:
                    run("docker", "image", "rm", ref)
        item.unlink()


def update():
    prefix = os.environ["REGISTRY_PREFIX"]
    require(re.fullmatch(r"[a-z0-9.-]+/[a-z0-9_-]+", prefix), "Bad registry")
    require(re.fullmatch(r"https://[a-zA-Z0-9.-]+", os.environ["SITE_URL"]), "Bad origin")
    require(not os.getenv("DATABASE_URL"), "Only local SQLite supported")
    require(not (STATE / "pending").exists(), "Inspect pending deployment")
    current = STATE / "current"
    previous = current.read_text() if current.exists() else ""
    guard()
    target = pair(prefix)
    if previous == target:
        return
    sha = target.split()[0]
    require(not previous or previous.split()[0] != sha, "SHA was republished")
    compose(sha, "config", "--quiet")
    stage(prefix, target)
    print("Verified", sha, flush=True)
    if os.getenv("STAGE_ONLY") != "0":
        return
    data = Path(os.environ["INKWELL_DATA_DIR"]).resolve(strict=True)
    running = set(run("docker", "ps", "--format", "{{.Names}}").splitlines())
    require(all(os.getenv(key) == "true" for key in
                ("TRUST_PROXY_HEADERS", "INKWELL_TRUST_PROXY_HEADERS", "INKWELL_TRUST_REAL_IP_HEADER")),
            "Check trusted proxy configuration before cutover")
    if previous:
        require(not running.intersection(LEGACY), "Git Deploy still running")
        for service in ("inkwell", "frontend"):
            cid = compose(previous.split()[0], "ps", "-q", service)
            require(cid and run("docker", "inspect", "-f", "{{.State.Health.Status}}", cid)
                    == "healthy", "Unhealthy previous release")
    else:
        require(os.environ.get("FIRST_SWITCH") == sha and running.issuperset(LEGACY),
                "First cutover requires matching FIRST_SWITCH and running Git Deploy")
    backend = compose(previous.split()[0], "ps", "-q", "inkwell") if previous else LEGACY[0]
    mount = run("docker", "inspect", "-f",
                '{{range .Mounts}}{{if eq .Destination "/app/data"}}{{.Source}}{{end}}{{end}}',
                backend)
    require(mount and Path(mount).samefile(data), "Wrong data directory")
    health()
    fallback = os.getenv("FIRST_FALLBACK", "") if not previous else ""
    rehearse(backup(data), sha, previous.split()[0] if previous else fallback)
    require(pair(prefix) == target, "Release changed during staging")
    guard()
    switch(target, previous, fallback)
    (STATE / ("managed-" + sha)).touch()
    cleanup(previous)


if __name__ == "__main__":
    os.umask(0o077)
    STATE.mkdir(exist_ok=True)
    with open("/run/inkwell-deploy.lock", "a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        update()
