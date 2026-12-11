# 服务

[English](serving.md)

发布按内容为每个文件命名：对象位于 `store/<aa>/<sha256>.<extension>`，其含义由索引承载。按路径访问文件的读取方，例如静态网站、查看器和下载工具，需要一个**解析器**把视图中的路径映射到对象。`sekai-exporter serve` 就是这样的解析器。它的核心，即 `sekai-serve` crate 的 `Resolver`，不做 I/O，因此同一份代码可以运行在其他宿主中，例如 S3 兼容存储桶前的边缘 worker。

解析器取代物化的路径树。路径树把每个文件复制或链接到固定路径，使存储的对象数随视图数成倍增加，并且无法原子地切换到新版本。解析出的路径树只存它的索引，所有视图共享同一批对象，新版本对所有路径同时生效。

## 视图及其路径索引

**视图**是建立在一次发布的对象之上的路径树：

| 视图 | 路径 |
|---|---|
| `canonical` | [发布](spec/publication.zh-CN.md)的路径：`<name>.asset.json`、`<name>.<extension>` 或 `<name>/<role>.<extension>` |
| `storage` | [storage 视图](spec/storage-view.zh-CN.md)的路径 |
| `story` | 发布的路径，限于 [story 视图](spec/story-view.zh-CN.md)的资产 |

视图的每次发布都向 store 写入一份**路径索引**，并在视图的指针 `<区服>/<视图>/current.json` 中以 `paths` 指向它。同一份指针还保存在 `<区服>/<视图>/versions/<发布版本>.json`，因此只要对象仍保留，较新的版本发布之后旧版本依然可访问。

路径索引由一个小的根文档和一系列**分块**组成，每个分块保存按字节序连续的一段路径，以及每个文件的哈希、扩展名、大小与媒体类型（[格式](spec/path-index.zh-CN.md)）。分块边界由路径的哈希而非位置决定，因此增加或改动少量路径的版本只改变包含它们的分块。未变的分块保留其哈希，发布下一个版本时只上传改变了的分块。

一次查找读取根，用二分查找找到范围包含该路径的分块，再在分块中二分查找该路径。根与分块只有在其字节的哈希与其名称一致时才被使用；解析器在[限制](#限制)之内把解码后的根与分块保留在内存中，因此在已读过的分块中查找不再读取任何内容。

## 路由

路由文件说明哪些 URL 路径指向哪些视图。路由按顺序尝试，第一条匹配的路由决定结果：

```json
{
  "routes": [
    { "pattern": "/jp-storage/{path}", "region": "jp", "view": "storage" },
    { "pattern": "/storage/{region}/{path}", "view": "storage" },
    { "pattern": "/story/{region}@{version}/{path}", "view": "story" },
    { "pattern": "/story/{region}/{path}", "view": "story" },
    { "pattern": "/{region}@{version}/{path}", "view": "canonical" },
    { "pattern": "/{region}/{path}", "view": "canonical" }
  ],
  "delivery": "bytes",
  "max_age": 60,
  "cors": "*"
}
```

模式以 `/` 开头，由 `/` 分隔的段组成。段可以是字面文本、占位符或两者兼有，例如 `{region}@{version}`；两个占位符之间必须有文本。占位符取所在段中直到其后文本首次出现之前的字符，这些字符必须构成名称：至多 200 字节的 ASCII 字母、数字、`.`、`_` 和 `-`，不全是点，也不是 Windows 保留给设备的名称，例如 `con` 或 `nul.json`。占位符取不到名称的路由不匹配，继续尝试下一条。第一条匹配的路由即使在其视图中没有该路径也决定结果，因此带字面文本的路由应排在更一般的路由之前。

| 占位符 | 含义 |
|---|---|
| `{region}` | 区服。由占位符或路由的 `region` 键给出，二者只能有一个 |
| `{view}` | 视图。由占位符或路由的 `view` 键给出，二者只能有一个 |
| `{version}` | 可选。已发布的版本：在该版本而非当前版本中解析路径 |
| `{form}` | 仅用于 `"listings": true` 路由。可选：资产形式；由占位符或路由的 `form` 键给出，二者至多有一个 |
| `{path}` | 路径路由必需，且是最后一段。URL 路径的剩余部分经百分号解码后，就是视图中的路径。为空或以 `/` 结尾的路径表示一个[目录](#目录) |

没有发布的区服、视图或版本视为不存在。

| 键 | 含义 |
|---|---|
| `delivery` | `"bytes"`：响应携带文件。`"redirect"`：响应重定向到 `store_url` 下 store 中的对象 |
| `store_url` | 使用 `"redirect"` 时 store 的 URL，对象位于 `<store_url>/<aa>/<sha256>.<extension>` |
| `max_age` | 响应可缓存的秒数，当前版本与指定版本相同。默认 60 |
| `cors` | 存在时，作为 `Access-Control-Allow-Origin` 的值 |

带 `"tree": true` 的路由指向视图的[目录树](#目录树)，而不是其路径。它的模式没有 `{path}`，只有在最后一段之后再无内容时 URL 路径才与它匹配，例如 `{ "pattern": "/trees/{region}/{view}", "tree": true }` 对应 `/trees/jp/storage`。同样，带 `"history": true` 的路由指向视图的[版本历史](#版本历史)，带 `"changes": true` 的路由指向某个版本的改动，例如 `{ "pattern": "/changes/{region}/{view}@{version}", "changes": true }` 对应 `/changes/jp/storage@6.1.0`，带 `"listings": true` 的路由指向视图的[形式列表](#形式列表)，例如 `{ "pattern": "/listings/{region}/{view}/{form}", "listings": true }` 对应 `/listings/jp/canonical/live2d-model`，或 `{ "pattern": "/listings/{region}/{view}", "listings": true }` 列出该视图的所有形式。一个路由至多指向其中之一。

路由文件若有其他键、有无效的模式，某条路由重复给出或未给出区服或视图，或在 `"listings": true` 之外给出或重复给出 `{form}` 与 `form`，解析器在启动时拒绝它。

## 响应

解析器回答 `GET`；对 `HEAD` 以 `GET` 的头回答，不带正文；对 `OPTIONS` 以 `204` 和允许的方法回答。没有路由匹配或视图中没有的路径返回 `404`，附带 `Cache-Control: public, max-age=<max_age>`。其他方法返回 `405`，超过 8192 字节的 URL 路径返回 `414`。无法读取的文件返回 `500`，附带 `Cache-Control: no-store`，原因列于[解析器检查什么](#解析器检查什么)。每个响应都带有 `X-Content-Type-Options: nosniff`，因此客户端只按给出的媒体类型看待文件。

使用 `"bytes"` 时，文件以 `200` 返回，附带：

| 头 | 值 |
|---|---|
| `Content-Type` | 文件的媒体类型 |
| `Content-Length` | 文件大小，或所请求范围的大小 |
| `ETag` | `"<sha256>"`，文件的哈希 |
| `Accept-Ranges` | `bytes` |
| `Content-Disposition` | `inline`，以路径的最后一段为文件名；不是 ASCII 时另以 UTF-8 的 `filename*` 给出，因此保存下来的文件保留其名称 |
| `Cache-Control` | `public, max-age=<max_age>`，当前版本与指定版本相同 |

单个字节范围 `bytes=<first>-<last>`、`bytes=<first>-` 或 `bytes=-<length>` 返回 `206`，附带 `Content-Range`。起点越过末尾的范围返回 `416`。请求多个范围，或 `If-Range` 不是文件的 `ETag` 时，返回整个文件。`If-None-Match` 列出文件的 `ETag` 或 `*` 时返回 `304`。

使用 `"redirect"` 时，文件以 `302` 重定向到其对象，附带相同的 `Cache-Control`。对象的 URL 永不改变，客户端或缓存可以任意长久地保留它。保存重定向文件的客户端以哈希为其命名；`"bytes"` 则保留路径中的名称。

设置 `cors` 时，每个响应都带有 `Access-Control-Allow-Origin`，并公开 `Accept-Ranges`、`Content-Disposition`、`Content-Range` 与 `ETag`；`OPTIONS` 允许请求头 `Range`、`If-None-Match` 与 `If-Range`。

视图的指针至多每 `max_age` 秒重新读取一次，因此新发布在这段时间内到达视图的每个路径，并且一次查找绝不会混用两个版本。不存在的指针也被记住同样长的时间，因此区服、视图或版本在首次发布后的 `max_age` 之内开始应答。

指定版本的指针也按同样的间隔重新读取，因为一个版本可以用同一个名称再次发布：`export` 每次运行都发布 `local`，`update --force` 把它找到的版本再发布一遍，转换器在此期间有改动时文件也随之不同。解析器在 `max_age` 之内以新文件应答；指定版本的响应可缓存的时间不超过当前版本的响应，因此客户端或缓存在两倍 `max_age` 之内拿到新文件。没有改变的文件保留其 `ETag`，即文件的哈希，所以带 `If-None-Match` 再次请求得到不带正文的 `304`。

## 目录

为空（根）或以 `/` 结尾的路径，例如 `/storage/jp/character/member/`，按同样的路由表示视图中的一个目录，可以是当前版本，也可以是指定版本。目录以 `200` 返回一份 JSON 文档（`application/json`），列出直接位于其下的内容：

| 键 | 值 |
|---|---|
| `format` | `"directory-listing"` |
| `version` | `1` |
| `view`、`published_version`、`revision` | 发布的这三项，取自其路径索引 |
| `path` | 该目录：根为空，其余以 `/` 结尾 |
| `directories` | 子目录的名称，按字节序 |
| `files` | 直接位于该目录下的每个文件的 `{ "name", "sha256", "extension", "size", "media_type" }`，按名称的字节序 |

视图中有文件位于其下的目录才存在；已发布视图的根总是存在。其他目录返回 `404`；请求目录时漏掉结尾的 `/` 也返回 `404`，因为这样的路径不指向任何文件。目录列表的 `ETag` 是文档的 `"<sha256>"`，`Cache-Control` 与 `If-None-Match` 与文件相同；对 `HEAD` 的回答给出文档的长度。

目录列表只由路径索引得出。一个目录下的路径是索引中按字节序连续的一段。解析器从这一段的开头读起，遇到某个子目录的第一个路径时，就越过该子目录下的所有路径继续，因此一次列表只读取该目录的某个文件或子目录在其中开始的分块，读过的分块与查找文件时一样被记住。所以每个视图的每个已发布版本都可以列出，而无需为此发布任何内容。

## 目录树

视图的每次发布还有一份[目录树](spec/directory-tree.zh-CN.md)：一份 gzip 压缩的 JSON 文档，按名称、大小与媒体类型列出视图的全部目录与文件。浏览整个视图的网页读取一次目录树，之后在同一发布版本中按路径读取各个文件，因此目录树与文件不会来自两个版本。

目录树路由把它当作文件回答：即视图指针在 `tree` 下指明的对象，`Content-Type` 为 `application/gzip`，`ETag` 是对象的哈希，文件名为 `directory-tree.json.gz`，分段请求与 `If-None-Match` 与文件相同；在 `"redirect"` 下则重定向到该对象。回答只需要指针。保留了目录树的客户端带 `If-None-Match` 再次请求，在新版本发布前得到 `304`，之后得到新的目录树。指针没有指明目录树的发布没有目录树，请求它返回 `404`。

## 版本历史

视图的每次发布还有一份[版本历史](spec/version-history.zh-CN.md)：视图的已发布版本，从新到旧，每个版本带有文件数，以及相对上一版本新增、删除、修改的文件数，和其中仅由转换改动的文件数。这些已知时，发布还有本版本的改动，按路径列出这些文件及其大小与媒体类型。跨版本跟踪视图的网页先读取历史，再读取所选版本的改动，并按路径读取任一版本中的文件。

历史与改动的路由按[目录树](#目录树)的方式回答：即指针在 `history` 或 `changes` 下指明的对象，`Content-Type` 为 `application/gzip`，文件名为 `version-history.json.gz` 或 `version-changes.json.gz`。不带 `{version}` 的路由回答当前版本，带它的路由回答所指定的版本，其历史截至该版本。指针没有指明历史或改动的发布没有这些文档，请求返回 `404`。

## 形式列表

采用 `index` 布局的每次发布（例如 `canonical`）都在指针的 `root` 下指明一份[索引根](spec/publication.zh-CN.md#2-内容)，其中按分块保存每种资产形式的列表。带 `"listings": true` 的路由把这些列表直接以 `200` `application/json` 文档提供，支持当前版本或指定版本，使 Live2D 查看器等读取方一次请求就能获得某形式的全部精确资产名，而无需逐级遍历目录。

当路由通过模式中的 `{form}` 或 `form` 键指明一种形式时，文档按 `name` 的字节序列出该形式的全部资产：

| 键 | 值 |
|---|---|
| `format` | `"form-listing"` |
| `version` | `1` |
| `view` | 路由指明的视图 |
| `published_version`、`revision` | 发布的版本与修订号，取自其索引根 |
| `form` | 请求的资产形式，例如 `"live2d-model"` |
| `assets` | 该形式每个资产的 `{ "name", "fingerprint", "size" }`，按 `name` 的字节序 |

当路由未指明形式时，文档按 `form` 的字节序列出该发布包含的所有形式：

| 键 | 值 |
|---|---|
| `format` | `"form-listings"` |
| `version` | `1` |
| `view` | 路由指明的视图 |
| `published_version`、`revision` | 发布的版本与修订号，取自其索引根 |
| `forms` | 索引根列出的每种形式的 `{ "form", "assets" }`，其中 `assets` 是该形式的资产总数 |

指针没有指明 `root` 的发布（例如 `storage` 视图）没有形式列表，请求返回 `404`；索引根中未列出的形式也返回 `404`。与[目录列表](#目录)一样，文档的 `ETag` 是其 `"<sha256>"`，`Cache-Control`、`If-None-Match` 与 `HEAD` 与文件相同，即使在 `"delivery": "redirect"` 下也直接返回 JSON。列出全部形式只读取索引根；列出单一形式则读取索引根及该形式的分块，并在[索引缓存限制](#限制)之内记住解码后的对象与生成的文档。

## 解析器检查什么

解析器既不轻信请求，也不轻信发布。

请求只能通过路由指向文件。请求中的区服、视图、版本与形式都是名称，因此它们指向的指针 `<区服>/<视图>/current.json` 或 `<区服>/<视图>/versions/<版本>.json` 是已发布根目录之下的文件。请求中的路径只在路径索引中查找，绝不成为文件名的一部分：被打开的文件是索引所指的对象 `<aa>/<sha256>.<extension>`。

发布只有在名副其实时才被使用。出现以下情况时，请求返回 `500`，宿主把原因写入日志：

- 指针无法读取、不是指针文档，或不是以 SHA-256 指向其索引根、路径索引、目录树、版本历史或改动；
- 路径索引的根或分块，或索引根与形式列表的分块缺失或无法读取、其哈希与名称不一致、索引根的版本或修订号与指针不符，或不符合其格式；
- 指针超过 64 KiB，或索引根、路径索引根、分块或拼装后的形式列表超过 64 MiB；
- 索引给文件的扩展名不是名称，或给出的媒体类型不能作为头的值；
- 文件的对象缺失，或不是大小与索引一致的文件。服务在发送第一个字节之前就发现这一点，因此被截断的对象是一个错误，而不是中途断掉的响应。发送对象时不对其字节计算哈希。

失败的内容不会被记住：指针或对象恢复完好之后，下一个请求就会读取它。

## 限制

解析器记住的内容不随请求给出的名称增长。达到限制时，最久未使用的内容被丢弃，再次需要时重新读取。

| 记住的内容 | 限制 |
|---|---|
| 指针，无论是否存在 | 1024 个 |
| 解码后的路径索引与索引根及其分块，以及由它们得出的目录列表与形式列表 | 512 MiB，由 `--cache` 设置 |

解码后的路径索引每个文件占 72 字节加上其路径的长度，因此一百万个文件、路径长 60 字节的视图约占 126 MiB。缓存能容纳所请求视图的索引时，每次查找都无需读取；缓存更小时，被丢弃的分块会重新读取。

`sekai-exporter serve` 的服务还限制客户端占用的资源：

| 客户端占用的资源 | 限制 |
|---|---|
| 同时保持的连接 | 256 个，由 `--connections` 设置。更多的连接等到其中一个关闭 |
| 请求头部 | 16 KiB，须在 30 秒内发完；更长的头部返回 `431`。连接等待下一个请求的时间与此相同 |
| 没有任何字节收发的连接 | 60 秒后关闭 |

服务没有针对单个客户端的限制，也没有最低传输速率。在任何人都能访问的地方，它应位于反向代理或 CDN 之后。

## 运行解析器

```bash
sekai-exporter serve <output> --routes <file> [--listen <address>] [--threads <n>]
    [--connections <n>] [--cache <bytes>]
```

该命令由 `serve` feature 构建，`full` 包含它。`<output>` 是 `export` 或 `update` 的输出目录：指针从 `<output>/published` 读取，对象从 `<output>/store` 读取。服务只读取该目录，目录不存在时不启动。`--listen` 默认为 `127.0.0.1:8080`；`--threads` 是回答请求的线程数，默认为逻辑 CPU 数。`--connections` 与 `--cache` 设置上述[限制](#限制)；`--cache` 接受字节数，例如 `1G`。解析器提供 HTTP/1.1；TLS 与 HTTP/2 由其前面的反向代理或 CDN 负责。客户端可以在发完请求后关闭连接的发送方向，仍然得到应答。

服务每以 `500` 回答一个请求，就向标准错误流写一行，给出指针或对象及其问题所在。标准错误流无法写入时，例如读取端已经离开的管道，这些行被丢弃，请求照常得到应答。

仓库根目录的 `Dockerfile` 构建一个镜像，其中的命令只带 `serve` feature 构建。`main` 上的每个提交都发布为 `ghcr.io/starmoe-org/sekai-exporter`，支持 `linux/amd64` 与 `linux/arm64`，标签为 `main` 以及提交哈希的前 12 个字符。每个发布版本 `v<版本>` 另带标签 `<版本>`，非预发布版本还带其次版本号标签，例如 `0.1`。镜像以无特权用户运行，只需读取输出目录。`Dockerfile` 的 `full` 目标包含带全部 feature 构建的命令和 `ffmpeg`，发布为同一镜像，标签是在上述标签前加 `full-`（`main` 对应 `full`），例如 `full-0.1`；它也能运行 `update` 和 `gc`。手动运行 `image` 工作流并把 `ref` 设为分支、标签或提交时，它构建该提交的两个镜像，只以提交哈希作标签，即 `<sha12>` 与 `full-<sha12>`，不移动其他任何标签：`gh workflow run image.yml -f ref=<分支>`。在带 `ref` 输入的工作流合入默认分支之前，还需用 `--ref` 指定一个含有它的分支作为要运行的工作流文件：`gh workflow run image.yml --ref <分支> -f ref=<分支>`；`gh run watch` 可跟踪该次运行。手动运行并把 `tag` 设为发布标签时，它像推送该标签一样构建该版本：

```bash
docker run -p 8080:8080 -v /path/to/output:/data:ro -v /path/to/routes.json:/routes.json:ro \
    ghcr.io/starmoe-org/sekai-exporter:main serve /data --routes /routes.json --listen 0.0.0.0:8080
```

## 其他宿主

核心是一个 `Resolver`：路由、检查、记住的内容与响应。宿主为每个请求开始一次查找（`Resolver::lookup`），给出自己时钟上的时间，并完成查找要求的读取：视图的指针、其路径索引的根，以及文件所在的一个分块或[目录列表](#目录)要读的分块，或[形式列表](#形式列表)所需的索引根与列表分块，每次读取都带有允许给出的最大字节数。查找以一个响应结束：状态码、头，以及无正文、一段短文本、目录列表或形式列表这样的文档，或某个对象的字节范围连同该对象应有的大小。宿主提供读取与时钟并写出响应，因此所有宿主的检查、记忆与应答都相同。`sekai-exporter serve` 的服务就是一个宿主，即该 crate 的 `server` feature 之下的 `sekai_serve::server`，其他程序同样可以运行它。存储桶前的边缘 worker 从存储桶读取，并按哈希缓存对象，因此指向同一对象的所有视图的所有路径共享一份缓存。
