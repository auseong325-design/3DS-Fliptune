#!/bin/bash
set -euo pipefail
bash link/build.sh host
cd tools/link-test
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1 DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE=1
export DOTNET_CLI_HOME="$(wslpath -w "$PWD")\\.cli"
dotnet.exe build LinkTest.csproj -c Release -p:NuGetAudit=false "${@}"
export LINK_TEST="$(wslpath -w "$PWD/bin/Release/net10.0-windows/LinkTest.dll")"
cd ../..
# Link just this integration test to the host archive.
test_bin=$(cargo rustc --offline -q -p ft-table --test pc --features pc-test --message-format=json-render-diagnostics   -- -L "native=$CARGO_TARGET_DIR/link-host" -l static=ftlink |   python3 -c 'import json,sys; print(next(obj["executable"] for obj in map(json.loads,sys.stdin) if obj.get("executable")))')
timeout 90 "$test_bin" --ignored --nocapture
