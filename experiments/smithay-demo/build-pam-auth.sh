#!/usr/bin/env bash
# Builds the lock screen's password helper to target/pam-auth. Prints its path.
# Links libpam.so.0 directly because the -devel package (libpam.so symlink, headers) is not installed.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$here/target"
gcc -O2 -Wall -Wextra -o "$here/target/pam-auth" "$here/src/pam-auth.c" /usr/lib64/libpam.so.0
echo "$here/target/pam-auth"
