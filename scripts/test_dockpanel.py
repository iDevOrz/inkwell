import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class Deploy(unittest.TestCase):
    def test_release(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)

            def git(*args):
                return subprocess.check_output(["git", *args], cwd=root, text=True).strip()

            git("init", "-b", "main")
            git("config", "user.name", "Test")
            git("config", "user.email", "test@example.org")
            git("remote", "add", "origin", ".")
            (root / "frontend").mkdir()
            for file in ["Dockerfile", "frontend/Dockerfile"]:
                (root / file).write_text("FROM source\n")
            git("add", ".")
            git("commit", "-m", "source")
            git("checkout", "-b", "release/git-deploy")
            for file in ["Dockerfile", "frontend/Dockerfile"]:
                (root / file).write_text("# local\nFROM old\n")
                (root / (file + ".dockerignore")).write_text("**\n")
            git("add", ".")
            git("commit", "-m", "offline")
            git("checkout", "main")
            for rev in ("first", "second"):
                git("checkout", "main")
                (root / "app").write_text(rev)
                git("add", "app")
                git("commit", "-m", rev)
                sha = git("rev-parse", "HEAD")
                env = dict(os.environ, GITHUB_SHA=sha, BACKEND="sha256:" + "a"*64,
                           FRONTEND="sha256:" + "b"*64)
                subprocess.run(["bash", ROOT / "scripts/publish_release.sh"],
                               cwd=root, env=env, check=True)
                self.assertEqual(git("show", "release/git-deploy:app"), rev)
                for file, service in [("Dockerfile", "backend"), ("frontend/Dockerfile", "frontend")]:
                    self.assertEqual(git("show", "release/git-deploy:" + file),
                                     f"# local\nFROM localhost/inkwell-{service}:{sha}")
                    self.assertEqual(git("show", "release/git-deploy:" + file + ".dockerignore"), "**")

    def test_switch(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            script = (ROOT / "deploy/dockpanel-update.sh").read_text()
            for path in ["/var/lib/inkwell-deploy", "/run/inkwell-deploy.lock", "/etc/inkwell-deploy"]:
                script = script.replace(path, str(root / Path(path).name))
            (root / "inkwell-deploy").mkdir()
            for service in ("backend", "frontend"):
                (root / "inkwell-deploy" / (service + ".curl")).write_text("fake")
            mocks = """
timeout() { shift; "$@"; }
flock() { :; }
awk() { cat </dev/null; return 0; }
df() { :; }
curl() {
  if [[ "$*" == *git/ref/heads* ]]; then
    printf '{"object":{"sha":"%s"}}' "$SHA"
  elif [[ "$*" == *images.lock* ]]; then
    echo "$SHA $B $F" >manifest
  fi
  if [[ "$*" == *config* ]]; then
    cat >/dev/null
    echo "$service" >>switched
    [[ -z "$FAIL" ]] || return 1
    touch "$service"
  fi
}
docker() {
  case "$1" in
    inspect)
      if [[ "$3" == *Running* ]]; then echo true
      elif [[ -f backend && "$4" == *backend ]]; then echo "$B"
      elif [[ -f frontend && "$4" == *frontend ]]; then echo "$F"
      else echo old; fi ;;
    exec)
      if [[ "$3" == printenv ]]; then
        printf '%s\\n' TRUST_PROXY_HEADERS=true INKWELL_TRUST_PROXY_HEADERS=true INKWELL_TRUST_REAL_IP_HEADER=true
      fi ;;
    image) if [[ "$*" == *backend* ]]; then echo "$B"; else echo "$F"; fi ;;
  esac
}
"""
            script = script.replace("umask 077", mocks)
            env = dict(os.environ, SHA="1"*40, REGISTRY_PREFIX="registry/ns", BLOG_URL="https://example.org",
                       B="sha256:"+"a"*64, F="sha256:"+"b"*64, STAGE_ONLY="1", FAIL="")
            def execute():
                return subprocess.run(["bash", "-c", script], cwd=root, env=env).returncode
            state = root / "inkwell-deploy"
            self.assertEqual(execute(), 0)
            self.assertFalse((state / "switched").exists())
            env.update(STAGE_ONLY="0", FAIL="1")
            self.assertNotEqual(execute(), 0)
            env.update(FAIL="")
            self.assertNotEqual(execute(), 0)
            self.assertEqual((state / "switched").read_text(), "backend\n")
            (state / "pending").unlink()
            self.assertEqual(execute(), 0)
            self.assertEqual(execute(), 0)
            self.assertEqual((state / "switched").read_text(), "backend\nbackend\nfrontend\n")
