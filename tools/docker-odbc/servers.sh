#!/bin/sh
# Starts the test database servers of the ODBC rows, or stops them. Written 2026-11-23 by lane interchange; not run: the
# orchestrator gives the container slot first. Each server listens on 127.0.0.1 only, with a throw-away password.
#   servers.sh up     start PostgreSQL, MariaDB and SQL Server, create the database `kelvin`, print the exports
#   servers.sh env    print the exports again
#   servers.sh down   remove the three containers and their data
# The exports name the connection strings that the tests of `database::tests_odbc_files` read. Run them from the
# machine that has the ODBC drivers: Windows has `PostgreSQL Unicode` and `ODBC Driver 17 for SQL Server`, no MySQL driver.
set -eu
PASSWORD='Kelvin-Test-1'
POSTGRES=kelvin-odbc-postgres
MARIADB=kelvin-odbc-mariadb
MSSQL=kelvin-odbc-mssql

exports() {
    echo "export KELVIN_ODBC_POSTGRES='Driver={PostgreSQL Unicode};Server=127.0.0.1;Port=55432;Database=kelvin;Uid=kelvin;Pwd=$PASSWORD;'"
    echo "export KELVIN_ODBC_MYSQL='Driver={MySQL ODBC 8.0 Unicode Driver};Server=127.0.0.1;Port=53306;Database=kelvin;User=kelvin;Password=$PASSWORD;'"
    echo "export KELVIN_ODBC_SQLSERVER='Driver={ODBC Driver 17 for SQL Server};Server=127.0.0.1,51433;Database=kelvin;UID=sa;PWD=$PASSWORD;TrustServerCertificate=yes;'"
}

case "${1:-}" in
up)
    docker run -d --name "$POSTGRES" -p 127.0.0.1:55432:5432 -e POSTGRES_USER=kelvin -e POSTGRES_PASSWORD="$PASSWORD" -e POSTGRES_DB=kelvin postgres:16
    docker run -d --name "$MARIADB" -p 127.0.0.1:53306:3306 -e MARIADB_USER=kelvin -e MARIADB_PASSWORD="$PASSWORD" -e MARIADB_ROOT_PASSWORD="$PASSWORD" -e MARIADB_DATABASE=kelvin mariadb:11
    docker run -d --name "$MSSQL" -p 127.0.0.1:51433:1433 -e ACCEPT_EULA=Y -e MSSQL_SA_PASSWORD="$PASSWORD" mcr.microsoft.com/mssql/server:2022-latest
    for attempt in $(seq 1 60); do
        if docker exec "$MSSQL" /opt/mssql-tools18/bin/sqlcmd -C -S localhost -U sa -P "$PASSWORD" -Q 'CREATE DATABASE kelvin' >/dev/null 2>&1; then
            break
        fi
        sleep 2
    done
    for attempt in $(seq 1 60); do
        if docker exec "$POSTGRES" pg_isready -U kelvin -d kelvin >/dev/null 2>&1; then
            break
        fi
        sleep 2
    done
    exports
    ;;
env)
    exports
    ;;
down)
    docker rm -f -v "$POSTGRES" "$MARIADB" "$MSSQL"
    ;;
*)
    echo "usage: servers.sh up|env|down" >&2
    exit 2
    ;;
esac
