#!/usr/bin/env bash
# DEMO ONLY. Stands in for the PAM helper so trying the demo never involves a real password:
# the password is "password". Same interface: arguments ignored, password on stdin, exit 0 or 1.
IFS= read -r typed
[ "$typed" = password ]
