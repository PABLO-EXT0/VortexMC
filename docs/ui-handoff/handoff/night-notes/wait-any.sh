#!/bin/bash
# exits when a page runner not yet reported finishes; prints which
S=/tmp/claude-1000/s/306288474776/scratchpad; touch $S/reported
while true; do for f in $S/*.runner; do n=$(basename $f .runner); grep -q exit $f && ! grep -qx $n $S/reported && { echo $n >> $S/reported; echo "FINISHED $n: $(cat $f)"; exit 0; }; done; sleep 30; done
