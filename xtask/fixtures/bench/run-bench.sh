#!/bin/sh
export TMP=C:/kelvin-build/tmp-bench TEMP=C:/kelvin-build/tmp-bench CARGO_TARGET_DIR=C:/kelvin-build/target-bench
export KELVIN_REF=D:/kelvin/ref KELVIN_ORACLE=D:/kelvin/oracle KICAD_CLI=D:/KiCad/bin/kicad-cli.exe KELVIN_KICAD_CONFIG=C:/kelvin-build/kicad-config KELVIN_NGSPICE=D:/kelvin/tools/ngspice/bin/ngspice_con.exe KELVIN_KIPY_VENV=C:/kelvin-build/kipy-venv KELVIN_BUILD_GUARD=C:/kelvin-build/build-guard.py KELVIN_OFFLINE=1
cd C:/Users/mukes/.t3/worktrees/kicadrust/dev-next
exec C:/kelvin-build/target-bench/debug/xtask.exe bench "$@"
