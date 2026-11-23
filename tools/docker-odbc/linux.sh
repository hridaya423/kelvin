#!/bin/sh
# Runs the database tests of the engine on Linux through unixODBC against a PostgreSQL server in a container. Written
# 2026-11-23 by lane interchange; not run: the orchestrator gives the container slot first.
#   linux.sh REPO REF
#     REPO  the root of the worktree (mounted read-only)
#     REF   the folder that holds `kicad/qa/data/dblib` (the KICAD reference tree, `D:/kelvin/ref`; mounted read-only)
# The image has unixODBC and the PostgreSQL and MariaDB drivers. The Linux driver names are `PostgreSQL Unicode` and
# `MariaDB Unicode`: the MySQL case needs `KELVIN_ODBC_MYSQL` with the second name and is left out of this run.
# The SQL Server driver of Microsoft (msodbcsql18) comes from Microsoft's package repository and is not in the image.
# The run proves the Linux library names of `crates/engine/src/database/odbc.rs` (`libodbc.so.2`) and the wide calls.
set -eu
REPO=${1:?the worktree}
REF=${2:?the reference folder}
HERE=$(cd "$(dirname "$0")" && pwd)
NETWORK=kelvin-odbc-net
POSTGRES=kelvin-odbc-linux-postgres
PASSWORD='Kelvin-Test-1'

docker build -t kelvin-odbc-linux -f "$HERE/Dockerfile.linux" "$HERE"
docker network create "$NETWORK" >/dev/null 2>&1 || true
docker rm -f -v "$POSTGRES" >/dev/null 2>&1 || true
docker run -d --name "$POSTGRES" --network "$NETWORK" -e POSTGRES_USER=kelvin -e POSTGRES_PASSWORD="$PASSWORD" -e POSTGRES_DB=kelvin postgres:16
for attempt in $(seq 1 60); do
    if docker exec "$POSTGRES" pg_isready -U kelvin -d kelvin >/dev/null 2>&1; then
        break
    fi
    sleep 2
done
status=0
docker run --rm --network "$NETWORK" \
    -v "$REPO":/work:ro -v "$REF":/ref:ro -v kelvin-odbc-target:/target \
    -e CARGO_TARGET_DIR=/target -e KELVIN_REF=/ref -e KELVIN_OFFLINE=1 \
    -e KELVIN_ODBC_POSTGRES="Driver={PostgreSQL Unicode};Server=$POSTGRES;Port=5432;Database=kelvin;Uid=kelvin;Pwd=$PASSWORD;" \
    -w /work kelvin-odbc-linux \
    cargo test -p kelvin-engine --lib database::tests_odbc_files::postgres -- --nocapture --test-threads=1 || status=$?
docker rm -f -v "$POSTGRES" >/dev/null 2>&1 || true
docker network rm "$NETWORK" >/dev/null 2>&1 || true
exit $status
