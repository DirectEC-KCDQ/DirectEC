# Public API

DirectEC publishes its news, its updates and its catalogue of components as static
files, and hosts the components themselves. Everything is read-only, and needs no
account.

| Address | Content |
|---|---|
| `https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC-API/main/v1/feed.json` | everything, in one request |
| `https://raw.githubusercontent.com/DirectEC-KCDQ/DirectEC-API/main/v1/components.json` | the catalogue alone |
| `https://github.com/DirectEC-KCDQ/DirectEC-API/releases/download/components/<file>` | a component, its notices or its source code |

They are in a small repository of their own,
[DirectEC-API](https://github.com/DirectEC-KCDQ/DirectEC-API), which stays public when this
one is private. Without an answer, the application keeps the catalogue it was built with.
When our copy of a component is out of reach, it comes from its `origin`, if it has one:
the Proton and the FEX that DirectEC builds have none.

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
  - `translations`: `title` and `text` by language (`es`, `pt`, `ru`), absent when there
    is none. The rest is in French.
  - `page`: publication on GitHub, absent for a simple announcement.
  - `version`: present when the publication holds the application itself.
  - `files[]`: packages to install, with `name`, `url`, `sha256` and `bytes`. A client
    must check `sha256` before using a file.
- `update`: the newest application of the channel of updates, with `version`, `url`,
  `sha256` and `bytes`. Absent when there is none. Android refuses it unless it has the
  same signature as the installed one.
- `catalog`: same format as
  [`third_party/manifests/catalog.json`](../third_party/manifests/catalog.json). A client
  uses the highest `revision` it knows. For each component:
  - `url`, `sha256`, `bytes`: the file. A client must check `sha256`.
  - `origin`: the same file at its publisher, when `url` is our copy.
  - `source`: repository and exact commit of its source code. The release `components`
    holds `<source.name>-notices.txt`, the licences of its authors, and for the LGPL
    `<source.name>-source.tar.gz`, the complete source code.

## Publishing

Everything is prepared here, then published by hand from a computer, once merged in `main`:
`bash tools/publish_api.sh <work folder>`. Releases are those of DirectEC-API.

- **An announcement**: add `api/news/<year>-<month>-<day>-<name>.md`, with a
  title (`# …`) and a text, in French: players read it. `<same name>.es.md`, `.pt.md` and
  `.ru.md` translate it.
- **An update of the application**: add `DirectEC-<version>.apk`, signed with the key of the
  project, to the release `update`, then publish. Phones are offered the highest version when
  DirectEC opens, unless the player turned it off, or when the player looks for updates.
- **Other files**: publish a GitHub release, then the API. Its `.zip`, `.wcp`, `.tar.zst`, `.tar.xz`, `.tar.gz`, `.7z` and
  `.so` files can then be installed from the application, and an `.apk` is announced as
  a new version. GitHub computes the digests.
- **A component of the catalogue**: change the manifest and increase its `revision`. Only
  the addresses of `PUBLISHERS` in [`tools/build_api.py`](../tools/build_api.py) are
  accepted: the authors of the components, DirectEC, and the publishers chosen by the
  owner of the project. With an `origin`, [`tools/host_components.py`](../tools/host_components.py)
  downloads the file, checks it and adds it to the release `components`. Without one, the
  file was built by DirectEC: put it in the work folder first. The sources of what is made
  of many projects are pinned in `third_party/manifests/sources.json`. A hosted file is
  never replaced: another content needs another name. Files without a licence that allows
  copies, such as DXVK-GPLAsync, stay at their publisher: their `url` is its address.
  The installers of Microsoft (`windows-modules`) are never hosted either: the phone takes
  them from Microsoft, and only keeps the libraries named by
  [`windows-modules.json`](../third_party/manifests/windows-modules.json).

The branch `main` of DirectEC-API is replaced each time: it must not be edited by hand.
