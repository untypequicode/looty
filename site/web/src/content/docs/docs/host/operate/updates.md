---
title: "Updates and version pinning"
seoTitle: "Update Looty and pin a version with Docker Compose"
description: "Update a self-hosted Looty instance with docker compose pull, pin a release with LOOTY_VERSION and read release notes before changes to the compose files."
---

By default the compose files use the `latest` images:

```sh
docker compose pull && docker compose up -d
```

To stay on a version, set `LOOTY_VERSION=<x.y.z>` in `.env` (the version of the web release) and run the same commands when you choose to move. Read the release notes (in the app, *What's new*, or on GitHub) before updating, and **back up first**. Database migrations run automatically at start.

When a new release changes the compose files (for example the PostgreSQL storage change in 0.30), the release notes say so: download the new compose file from the release and compare with yours.

## Hear about new versions

Looty asks super administrators whether they want to be told. Change the choice in *Administration > Instance > Updates*; `LOOTY_UPDATE_CHECK`, when set, wins and locks the setting.

Once on, the server reads the list of versions on GitHub every 6 hours. Each super administrator gets one notification per version (and an email if the instance sends them), which they can turn off in their notification settings. No data from the instance is sent, and Looty never updates itself.
