#!/usr/bin/env bash
# On the Windows PC (Git Bash): pack what a Linux PC needs into build/lcs-linux.tar. Holds your own game files: do not share.
set -euo pipefail
cd "$(dirname "$0")/.."
tar -cf build/lcs-linux.tar --exclude=engine/target build.py engine game runtime translator tools build/recomp/G build/recomp/M build/recomp/O build/data
ls -lh build/lcs-linux.tar
