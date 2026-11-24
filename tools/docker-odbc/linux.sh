#!/bin/sh
# Runs the database tests of the engine on Linux through unixODBC against a PostgreSQL server inside one container.
#   linux.sh SRC REF
#     SRC  a copy of the tracked source files (`git archive HEAD | tar -x -C SRC`)
#     REF  a folder that holds `kicad/qa/data/dblib` (a copy of that folder, never the reference tree itself)
# Run 2026-11-24 (finish lane views): 22 `database::` tests pass, among them the 4 PostgreSQL cases and the data source name case.
# The image has the Rust toolchain, unixODBC and the PostgreSQL driver (`PostgreSQL Unicode`). The target folder is a
# Docker volume. The server runs in the same container as the tests, as the user `postgres`.
set -eu
SRC=${1:?the source copy}
REF=${2:?the reference copy}
HERE=$(cd "$(dirname "$0")" && pwd)
docker build -t kelvin-linux-build:1 -f "$HERE/Dockerfile.linux" "$HERE"
docker run --rm --name kelvin-linux-odbc --memory 12g -v "$SRC":/src -v "$REF":/ref:ro -v kelvin-linux-target:/target -v kelvin-linux-cargo:/cargo \
    -e CARGO_TARGET_DIR=/target -e CARGO_HOME=/cargo -e KELVIN_REF=/ref -e KELVIN_OFFLINE=1 -w /src kelvin-linux-build:1 bash -c '
set -eu
service postgresql start
for i in $(seq 1 30); do su postgres -c pg_isready >/dev/null 2>&1 && break; sleep 1; done
su postgres -c "psql -c \"CREATE ROLE kelvin LOGIN PASSWORD '"'"'Kelvin-Test-1'"'"'\"" || true
su postgres -c "psql -c \"CREATE DATABASE kelvin OWNER kelvin\"" || true
printf "[kelvin_pg]\nDriver = PostgreSQL Unicode\nServername = 127.0.0.1\nPort = 5432\nDatabase = kelvin\n" > /tmp/odbc.ini
export ODBCINI=/tmp/odbc.ini KELVIN_ODBC_DSN=kelvin_pg KELVIN_ODBC_DSN_LOGIN=kelvin:Kelvin-Test-1
export KELVIN_ODBC_POSTGRES="Driver={PostgreSQL Unicode};Server=127.0.0.1;Port=5432;Database=kelvin;Uid=kelvin;Pwd=Kelvin-Test-1;"
cargo test -p kelvin-engine --lib database:: -- --test-threads=1'
