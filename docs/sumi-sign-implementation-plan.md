# Sumi: sign the built PDF: implementation plan

The Sign button is described in `apps/sumi/README.md`. Decided 2026-12-21: URL and token only in Sumi's
`settings.json` (Settings → Signing), never in a project or this repository; contracts with another party are not
signed from Sumi (the service refuses them); Sign builds first.

## Open

1. (owner) In Settings → Signing, enter the service URL and the token from `dokku config:get sign SIGN_API_TOKEN`,
   sign one policy and open the signed copy in a PDF reader. Then delete this file.
