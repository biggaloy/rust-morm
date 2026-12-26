#!/bin/sh
# Builds the de_DE.utf8 and es_ES.utf8 locales in the Postgres server's
# container, so step 14's stale-session tests can set lc_messages to them:
# every stale signal must be recognised whatever language the server sends
# (R-1245, T-0151, T-0152). The postgres image ships the locale sources and
# Postgres's message translations, but generates only en_US.
#
# Usage: docker exec -i "$SERVER" sh -s < .github/scripts/message_locales.sh
#
# covers: R-1245
set -eu
for l in de_DE es_ES; do
    # -c writes the locale despite warnings, which localedef reports with a
    # failing status; the check after it is what decides.
    if ! localedef -i "$l" -c -f UTF-8 "$l.UTF-8"; then
        echo "localedef $l reported warnings" >&2
    fi
    locale -a | grep -qx "$l.utf8"
done
