# Public API

DirectEC publishes its news, its updates and its catalogue of components as static
files. Anyone may read them, without an account.

| Address | Content |
|---|---|
| `https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC/api/v1/feed.json` | everything, in one request |
| `https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC/api/v1/components.json` | the catalogue alone |

They only answer while the repository is public.

## Limits

Clients must stay under **50 requests per hour**, as the application does, and should
send back the `ETag` of the last answer in `If-None-Match`. Nothing on the server can
enforce this number: GitHub serves the files, and applies its own limits by address.

## Format

[`api/example.json`](../api/example.json) shows a whole answer. Fields may be added to
version 1; clients ignore those they do not know. Anything else gets a new version.

- `schema`: always 1.
- `news[]`: most recent first, at most 30.
  - `id`, `date` (`YYYY-MM-DD`), `title`, `text` (Markdown, may be empty).
  - `page`: publication on GitHub, absent for a simple announcement.
  - `version`: present when the publication holds the application itself.
  - `files[]`: packages to install, with `name`, `url`, `sha256` and `bytes`. A client
    must check `sha256` before using a file.
- `catalog`: same format as
  [`third_party/manifests/catalog.json`](../third_party/manifests/catalog.json). A client
  uses the highest `revision` it knows.

## Publishing

- **An announcement**: add `api/news/<year>-<month>-<day>-<name>.md` to `main`, with a
  title (`# …`) and a text, in French: players read it.
- **An update**: publish a GitHub release. Its `.zip`, `.wcp`, `.tar.zst`, `.tar.xz` and
  `.so` files can then be installed from the application, and an `.apk` is announced as
  a new version. GitHub computes the digests.
- **A component of the catalogue**: change the manifest and increase its `revision`. Only
  the addresses of `PUBLISHERS` in [`tools/build_api.py`](../tools/build_api.py) are
  accepted: the authors of the component, or DirectEC when it is built from their
  sources. Repackaged files are refused.

The workflow `API` then rebuilds the branch `api`, which must not be edited by hand.
