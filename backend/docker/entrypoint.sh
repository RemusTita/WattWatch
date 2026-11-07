#!/bin/sh
# AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
# Container start-up: create the admin account if it is missing, seed the demo
# history on the first start, then run the server.
set -eu

if [ -n "${ADMIN_PASSWORD:-}" ]; then
    WATTWATCH_PASSWORD="$ADMIN_PASSWORD" \
        wattwatch create-user --username "$ADMIN_USERNAME" --role admin --skip-existing
else
    echo "ADMIN_PASSWORD not set: no admin seeded, the server prints a setup code instead"
fi

# Seeding a year writes about three million rows, so it runs once per data
# volume. Delete the marker (or the volume) to seed again.
marker=/app/data/.seeded
if [ "${SEED_MONTHS:-0}" -gt 0 ] && [ ! -f "$marker" ]; then
    echo "seeding $SEED_MONTHS months of demo history (first start only)..."
    wattwatch seed-history --months "$SEED_MONTHS"
    date -u +%FT%TZ > "$marker"
fi

exec wattwatch serve "$@"
