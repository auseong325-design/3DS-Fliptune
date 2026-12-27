#!/bin/bash
set -euo pipefail
bash link/build.sh host
cd tools/link-test
export DOTNET_CLI_TELEMETRY_OPTOUT=1 DOTNET_NOLOGO=1 DOTNET_CLI_WORKLOAD_UPDATE_NOTIFY_DISABLE=1
export DOTNET_CLI_HOME="$(wslpath -w "$PWD")\\.cli"
dotnet.exe build LinkTest.csproj -c Release -p:NuGetAudit=false "${@}"
export LINK_TEST="$(wslpath -w "$PWD/bin/Release/net10.0-windows/LinkTest.dll")"
cd ../..
export RUSTFLAGS="--cfg ft_schannel -L native=$CARGO_TARGET_DIR/link-host -l static=ftlink"
timeout 100 cargo test --offline -q -p ft-link --features native --lib long_schannel -- --ignored --nocapture
