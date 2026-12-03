#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

usage() {
    echo "Usage: $0 {migrate|stage|switch|retire} {blue|green} [image-commit-sha]" >&2
    exit 2
}

[[ $# -ge 2 && $# -le 3 ]] || usage
action=$1
slot=$2
case "$slot" in
    blue) port=3100 ;;
    green) port=3101 ;;
    *) usage ;;
esac

case "$action" in
    migrate|stage) [[ ${3:-} =~ ^[a-f0-9]{40}$ ]] || usage ;;
    switch|retire) [[ $# -eq 2 ]] || usage ;;
    *) usage ;;
esac

# Docker and Nginx operations for a deployment must run serially.
exec 9>.inkwell-deploy.lock
flock -n 9 || { echo "Another Inkwell deployment is running" >&2; exit 1; }

include=${INKWELL_NGINX_INCLUDE:-/etc/nginx/inkwell-upstream.inc}
active=$(cat "$include")
target="proxy_pass http://127.0.0.1:$port;"
case "$active" in
    "proxy_pass http://127.0.0.1:3000;"|"proxy_pass http://127.0.0.1:3100;"|"proxy_pass http://127.0.0.1:3101;") ;;
    *) echo "Unrecognized Inkwell Nginx include: $include" >&2; exit 1 ;;
esac

draining=.inkwell-nginx-workers
if [[ "$action" == stage || "$action" == retire ]]; then
    [[ "$active" != "$target" ]] || { echo "$slot is serving traffic" >&2; exit 1; }
    if [[ -f "$draining" ]]; then
        while IFS= read -r pid; do
            if [[ "$(ps -p "$pid" -o args= || true)" == "nginx: worker process"* ]]; then
                echo "Nginx is still draining old workers; retry after they exit" >&2
                exit 1
            fi
        done < "$draining"
        rm -f -- "$draining"
    fi
fi

export INKWELL_SLOT=$slot INKWELL_PORT=$port INKWELL_IMAGE_TAG=${3:-unused}
compose() {
    docker compose -p "inkwell-$slot" -f docker-compose.yml -f compose.offline.yml -f compose.blue-green.yml "$@"
}

check_stack_config() {
    compose config --format json | python3 -c '
import json, os, sys
s = json.load(sys.stdin)["services"]["inkwell"]
if not s["environment"]["DATABASE_URL"].startswith(("postgresql://", "postgres://")):
    sys.exit("Blue-green deploys require a shared PostgreSQL database")
volume = next(v for v in s["volumes"] if v["target"] == "/app/data")
if volume["type"] != "bind" or not os.path.isdir(volume["source"]):
    sys.exit("Create the shared INKWELL_DATA_DIR before deploying")
'
}

replace_include() {
    local payload=$1
    local temporary
    temporary=$(sudo mktemp "${include}.XXXXXX")
    if ! printf '%s\n' "$payload" | sudo tee "$temporary" >/dev/null ||
        ! sudo chmod 0644 "$temporary" || ! sudo mv -f -- "$temporary" "$include"; then
        sudo rm -f -- "$temporary"
        return 1
    fi
}

case "$action" in
    migrate)
        check_stack_config
        docker image inspect "inkwell-backend:$INKWELL_IMAGE_TAG" >/dev/null
        compose run --rm --no-deps --pull never inkwell inkwell migrate
        ;;
    stage)
        check_stack_config
        docker image inspect "inkwell-backend:$INKWELL_IMAGE_TAG" "inkwell-frontend:$INKWELL_IMAGE_TAG" >/dev/null
        compose up -d --no-build --pull never --wait
        curl -fsS --max-time 10 "http://127.0.0.1:$port/healthz" >/dev/null
        curl -fsS --max-time 10 "http://127.0.0.1:$port/" >/dev/null
        ;;
    switch)
        if [[ "$active" == "$target" ]]; then
            exit 0
        fi
        curl -fsS --max-time 10 "http://127.0.0.1:$port/healthz" >/dev/null
        curl -fsS --max-time 10 "http://127.0.0.1:$port/" >/dev/null
        nginx_config=$(sudo nginx -T 2>&1)
        grep -Fxq "# configuration file $include:" <<< "$nginx_config" ||
            { echo "Nginx is not configured to use $include" >&2; exit 1; }
        # Record workers before signaling reload, so even an immediate retire
        # waits until the old workers and their in-flight requests have exited.
        ps -eo pid=,args= | awk '$2 == "nginx:" && $3 == "worker" {print $1}' >> "$draining"
        replace_include "$target"
        if ! (sudo nginx -t && sudo nginx -s reload); then
            replace_include "$active"
            sudo nginx -t
            sudo nginx -s reload
            echo "Switch failed; previous upstream restored" >&2
            exit 1
        fi
        ;;
    retire)
        compose down
        ;;
esac
