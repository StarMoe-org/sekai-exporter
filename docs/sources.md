# Sources

[中文](sources.zh-CN.md)

A source supplies inputs: the current version of a region, its manifest, and bundle bytes by name. Bytes become inputs as soon as they arrive, identified by their SHA-256. Every later derivation knows inputs only by hash and does not depend on where the bytes came from.

## Kinds of source

| Source | Supplies | Used for |
|---|---|---|
| `cp` | Versions, manifests and bundles from the distribution service used by the Japanese and English versions | `jp`, `en` |
| `nuverse` | Versions, manifests and bundles from the distribution service used by the Chinese, Taiwanese and Korean versions | `cn`, `tw`, `kr` |
| `dir` | Bundles already present in a local directory | Offline runs and tests |
| `apk` | The player data, the cue sheets and the Unity bundles of the streaming assets of a client package, read with a TPK file of engine class layouts: by `export`, and by `update --client` from the `package` entry of a region | The `client` feature |

A `dir` region takes its bundles from its directory. A `cp` or `nuverse` region downloads the manifest and the bundles and records them in `<output>/inputs`, which holds game data (see [The input store](#the-input-store)).

The game data tables have their own source, the `tables` entry of a region: `git` reads a repository of table dumps over HTTP at its current revision, through a `revision` address and a `table` address template, and `dir` reads `<table>.json` files from a local directory. The `revision` address gives either a JSON document whose `revision_field` (by default `sha`) holds the revision, such as a commit of a repository API, or the ref advertisement of the repository from its Git service, `<repository>/info/refs?service=git-upload-pack`, whose `HEAD` is the revision. `update --watch` reads the revision at every check, so the Git service suits a source that an API allows only a few requests an hour. The revision is recorded in the [table identity](#version-identity) of the version, and the assets built from the tables are evaluated in the [table stage](pipeline.md#table-stage).

## Region configuration

A region of `"kind": "dir"` needs only `"directory"`: the files under it are its bundles, named by their relative paths, and their dependencies are read from the external files the bundles name (see [Streaming evaluation](pipeline.md#streaming-evaluation)). Any region can list `"stores"`, the output directories of earlier runs. A bundle with the same declared hash is copied from the first of them that holds it instead of being downloaded.

Regions are defined by the deployer in a JSON configuration file, which is passed to the exporter with `--config`. The exporter contains no addresses, application identifiers or client identities. An entry gives the protocol of the region (`kind`: `cp` or `nuverse`), its platform, its hosts, its address templates, the client identity (application version, application hash, asset version and asset hash, Unity version, user agent, device model and operating system), the names of its secrets, an optional feed and the network settings. The Unity version is only sent with requests: readers follow the format versions stored in each file. **The configuration never contains secret values.**

```json
{
  "regions": {
    "example": {
      "kind": "nuverse",
      "platform": "ios",
      "hosts": ["cdn-a.example.invalid", "cdn-b.example.invalid"],
      "urls": {
        "version": "https://{host}/{application_version}/{platform}/version",
        "manifest": "https://{host}/{application_version}/{platform}{value}/manifest",
        "bundle": "https://{host}/{application_version}/{download_path}/{bundle}"
      },
      "client": { "application_version": "1.0.0" },
      "secrets": { "key": "SEKAI_MANIFEST_KEY", "iv": "SEKAI_MANIFEST_IV", "hca": "SEKAI_HCA_KEY" },
      "feed": "https://feed.example.invalid/versions.json",
      "tables": {
        "kind": "git",
        "revision": "https://tables.example.invalid/commits/HEAD",
        "table": "https://tables.example.invalid/{revision}/{name}.json"
      },
      "network": { "concurrency": 8, "rate_limit": 20, "retries": 4, "back_off_ms": 500 }
    }
  }
}
```

An address template replaces each `{name}` with its value:

| Template | `cp` | `nuverse` |
|---|---|---|
| `signature` (optional) | none | not used |
| `version` | `application_version`, `application_hash` | `host`, `application_version`, `platform` |
| `manifest` | `profile`, `host_hash`, `asset_version`, `asset_hash`, `platform` | `host`, `application_version`, `platform`, `value` |
| `bundle` | The names of `manifest`, and `bundle` | The names of `manifest`, and `download_path`, `bundle` |

A region can also name its client package in a `package` entry, which `update --client` reads:

```json
"package": {
  "path": "clients/1.0.0/app.xapk",
  "class_table": "layouts/classes.tpk",
  "script_table": "layouts/scripts.jsonl.gz"
}
```

`path` is an APK or an XAPK, `class_table` a TPK file of engine class layouts and `script_table`, which may be left out, a gzipped JSON lines file of script layouts. The player data becomes one bundle, `player`. The cue sheets of the streaming assets, the files under `assets/` with the extension `.acb`, become a second bundle, `streamingassets`, whose entries are named by their paths under `assets/`. They are the only CRI files a form reads: the audio form converts a cue sheet from its own bytes, so the other CRI files, such as wave banks, the project file and movies, are not read. The client also loads Unity bundles from its streaming assets without downloading them: bundles of its own, such as the fonts of a client, and downloaded bundles shipped ahead in the package, which keep the header of a download. Each is a bundle of the package under the name its `AssetBundle` object gives it, after those two, in name order. The content of the package is the SHA-256 of a line `<bundle> <SHA-256 of the bundle>` for each bundle, in that order. The version is named `<application version>-<the first 12 hexadecimal digits of the content>`, so two packages with the same application version and different contents are two versions.

The player data holds many sprites that the client shows without loading them by path, such as the default frames of honors. The sprite is the loose class of a client package: a sprite that no container path names is an asset all the same, named `player/loose/Sprite/<sprite name>`. The client also loads materials by path, and the textures a material uses are often named by no container path of their own, such as the cross shadow under the characters of a live. A texture (`Texture2D`, `Cubemap`, `Texture2DArray` or `Texture3D`) that no container path names is therefore an asset as well when a material of the same bundle that a container path names refers to it, named `player/loose/<class>/<texture name>`, for example `player/loose/Texture2D/shadow`. Objects that share a name are told apart by the [naming rules](architecture.md#identity), by their path IDs and serialized files.

A region can also have a `story` entry, which gives it the [story view](spec/story-view.md): `update` publishes the assets of the bundles that hold its scenarios first, at `<region>/story`, and then the whole version.

```json
"story": {}
```

With `"only"`, a list of bundle name prefixes such as `["character/member/", "event_story/"]`, the view holds the bundles whose names start with one of them, with the bundles they depend on; without it, the bundles in which the `episode` form looks for scenarios. A list that is empty or holds an empty prefix is an error. An exporter older than the entry refuses a configuration that has it, so give a region a story view only once the exporter that reads the configuration knows it.

## Version discovery

The candidates for the client identity are the configuration (which gives application version, application hash, asset version and asset hash), the external feed of current versions, and the client identity of the last complete run; for one application version, the configuration alone. They are tried with the newest application version first, and the first that the region's version endpoint confirms is adopted. With `force`, the configuration is the only candidate.

A feed is a JSON document with the fields `appVersion`, `appHash`, `assetVersion`, `assetHash` and `multiPlayVersion`, optionally under `production_<platform>`. For regions whose distribution paths are keyed by the bundle version, an application version `x.y.z` that the endpoint does not recognize is retried as `x.y.0`. A value set with `force` is a pin: it is not replaced by discovery until it is removed, which allows a rollback. Each region is checked independently, so a failure in one region does not delay the others.

## Version identity

The state of a region has three separate parts, and each decides something different.

| Part | Fields | When it changes |
|---|---|---|
| **Asset identity** | `cp`: asset version, asset hash, profile and asset host hash. `nuverse`: the application version of the distribution paths and the value of the version endpoint. `client`: the application version that the player settings of the package give, and the content of the package | The addresses of the manifest and the bundles change, so the manifest is read again and P1 to P3 run |
| **Table identity** | The table revision: the commit of the dump repository, or the hash of the files of a `dir` source | Only table rows can differ. Stored bundles and their indexes are reused, and only the assets whose rows changed are evaluated again |
| **Client identity** | Application version, application hash and multiplayer version | Recorded with the version, and no asset depends on it. For `cp` it is the key that finds the asset host hash, so the asset identity is read through it |

A committed version is named by its asset identity and table identity together, so an update of the tables alone is a new version that shares every unaffected output with the previous one.

## Declared hashes and content hashes

A manifest row declares a bundle hash (`hash` for `cp`, `crc` for `nuverse`) and other fields, such as a size. These are two different kinds of hash from the SHA-256 that identifies a stored input:

- The **declared hash** decides whether a bundle is fetched again. A bundle whose declared hash matches the last run is not downloaded, and keeps its stored bytes and its index. The other declared fields can change while the declared hash stays the same, so they are recorded but not compared.
- The **content hash** is the SHA-256 the exporter computes while the bytes arrive. Everything after the download identifies the bundle by it.

A declared hash is a label, not a digest of the file. Bundles with the same declared hash can be served with different bytes under the paths of different versions, including different streamed data, and bundles with different declared hashes can hold identical objects. Runs therefore do not repeat a download to compare it, and incremental work follows the content of objects and of the resource entries of their bundles, as described in the [pipeline](pipeline.md#invariants).

## Credentials

Manifests and interface responses are encrypted. The decryption keys, the keys for encrypted CRI audio and video, and the guest account used by the Japanese version are **secrets**.

- Each secret has a name. Its value is read from an environment variable of that name, or from a secret file outside the repository.
- Secret values are never written to logs, reports, the catalog or asset documents. Reports name the secret that was used, not its value.
- The guest account is created once by `sekai-exporter account`, and is then stored as a secret and reused. Runs do not create accounts. A `cp` region that names the secret `secrets.account` and has the addresses `urls.account` and `urls.login` takes its asset version from logging in with that account.
- The configuration holds only the name of each secret. Its value must be obtained by the user from their own client, and is written as hexadecimal.
- `secrets.hca` is optional and names the key of encrypted HCA audio, a 64-bit number written as one to sixteen hexadecimal digits. The audio converter decrypts with it and the subkey stored in each cue sheet. Without it, encrypted audio is reported with the error `missing_key`.

## Network

Each source can be configured with a proxy (HTTP or SOCKS), a concurrency limit, a number of connection pools, a rate limit, retries with back-off and host rotation.

`connections`, 1 by default, is the number of connection pools, which requests take in turn. A host that speaks HTTP/2 gets one connection from each pool and carries its requests side by side, so with one pool all downloads from that host share a connection; a host that speaks only HTTP/1.1 gets a connection for each request in flight either way. Where one connection is slower than the path allows, as through a distant proxy, more connections carry more: with `"concurrency": 64` and `"connections": 8`, an HTTP/2 host gets eight connections of about eight downloads each. A connection can also slow to a few kilobytes a second while a new one to the same host is fast. Once at most eight downloads are in flight, as at the end of a batch, a download that brings less than 512 KiB in 10 seconds crawls. With more in flight, each is slow for its share of the connections, so a download crawls when it brings less than 512 KiB in 10 seconds and less than an eighth of its share, what all downloads brought in those seconds divided by how many were in flight as they began or are at their end, whichever is more; downloads that are all slow because the path is slow are left alone. A download that crawls is dropped, every pool takes a new connection for the requests after it, and the download is tried again. A bundle whose download still fails in a way that trying again can change (the connection failed, stalled or was cut off, or the host answered 408, 429 or 5xx) once its retries are spent is downloaded again after 30 seconds and, if that fails too, after two more minutes, while the other downloads go on in the remaining slots of the fetch; only then does it fail, which leaves the version incomplete. A run downloads at most 16 bundles again this way, so when the source fails for every bundle, as when a proxy is gone, the bundles after them fail at once.

Manifests carry no content digest. The exporter checks the length of each bundle, against the declared size for `nuverse` and against the length of the response for `cp`, whose declared size is not the size of the download, and records its SHA-256.

## The input store

`update` records the bundles it fetches in `<output>/inputs`, a content-addressed store named by the SHA-256 of each bundle, and reads them from there when a bundle is needed again. The bundles of the last version, with their content and the files they hold, are kept in the [state of the region](publishing.md#the-state-of-a-region), so a bundle whose declared hash is unchanged is neither downloaded nor read again. [`gc`](publishing.md#collecting-garbage) deletes the bundles that no region fetched last. **The input store contains game data and must be private.** It must not be published with the outputs.
