#!/usr/bin/env bash
set -euo pipefail
log="$RUNNER_TEMP/android-unit-$ABI.log"
for wait in 0 30 90; do
    sleep "$wait"
    if gradle --no-daemon --max-workers=2 -PvortexAbi="$ABI" :app:testDebugUnitTest -x :app:verifyNativeLibrary "$@" 2>&1 | tee "$log"; then
        exit 0
    fi
    # Do not retry assertions or compile failures.
    grep -Eq 'Received status code (429|502|503|504) |Read timed out|Connection reset by peer' "$log" || exit 1
done
exit 1
