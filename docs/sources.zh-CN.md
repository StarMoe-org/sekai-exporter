# 来源

[English](sources.md)

来源负责提供输入：某个区服的当前版本、其清单，以及按名称获取的资源包字节。字节一经取得即成为输入，以其 SHA-256 标识。此后的所有派生只通过哈希识别输入，与字节的出处无关。

## 来源的种类

| 来源 | 提供的内容 | 用途 |
|---|---|---|
| `cp` | 日服与美服所用分发服务的版本、清单与资源包 | `jp`、`en` |
| `nuverse` | 国服、台服与韩服所用分发服务的版本、清单与资源包 | `cn`、`tw`、`kr` |
| `dir` | 本地目录中已有的资源包 | 离线运行与测试 |
| `apk` | 客户端安装包中的 player data，以及 streaming assets 中的 cue sheet 与 Unity 资源包，配合引擎类布局的 TPK 文件读取：由 `export` 读取，或由 `update --client` 按区服的 `package` 项读取 | `client` feature |

`dir` 区服从其目录取得资源包。`cp` 或 `nuverse` 区服下载清单与资源包，并记录在 `<输出目录>/inputs` 中，该目录存放游戏数据（参见[输入 store](#输入-store)）。

游戏数据表有自己的来源，即区服配置的 `tables` 项：`git` 通过 HTTP 经 `revision` 地址与 `table` 地址模板读取表转储仓库的当前修订，`dir` 读取本地目录中的 `<表名>.json` 文件。`revision` 地址给出的可以是 JSON 文档，其 `revision_field` 字段（默认 `sha`）即修订号，例如仓库 API 返回的提交；也可以是仓库 Git 服务的引用通告 `<仓库>/info/refs?service=git-upload-pack`，其 `HEAD` 即修订号。`update --watch` 每次检查都会读取修订号，所以当 API 每小时只允许少量请求时，适合改用 Git 服务。修订号记录在版本的[数据表身份](#版本身份)中，由数据表构建的资产在[数据表阶段](pipeline.zh-CN.md#数据表阶段)求值。

## 区服配置

`"kind": "dir"` 的区服只需要 `"directory"`：其下的文件即资源包，以相对路径命名，其依赖从资源包列出的外部文件读出（参见[流式求值](pipeline.zh-CN.md#流式求值)）。任何区服都可以列出 `"stores"`，即较早运行的输出目录；声明哈希相同的资源包从其中第一个持有者复制，不再下载。

区服由部署方在一份 JSON 配置文件中定义，并通过 `--config` 传给导出器。导出器本身不含任何地址、应用标识或客户端身份。每个条目给出该区服的协议（`kind`：`cp` 或 `nuverse`）、平台、主机、地址模板、客户端身份（应用版本、应用哈希、资源版本与资源哈希、Unity 版本、用户代理、设备型号与操作系统）、所用密钥的名称、可选的信息源以及网络设置。Unity 版本只随请求发送：读取器依据每个文件内存储的格式版本。**配置中绝不包含密钥的值。**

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

地址模板把每个 `{name}` 替换为对应的值：

| 模板 | `cp` | `nuverse` |
|---|---|---|
| `signature`（可选） | 无 | 不使用 |
| `version` | `application_version`、`application_hash` | `host`、`application_version`、`platform` |
| `manifest` | `profile`、`host_hash`、`asset_version`、`asset_hash`、`platform` | `host`、`application_version`、`platform`、`value` |
| `bundle` | `manifest` 的全部名称，以及 `bundle` | `manifest` 的全部名称，以及 `download_path`、`bundle` |

区服还可以在 `package` 项中指明其客户端安装包，供 `update --client` 读取：

```json
"package": {
  "path": "clients/1.0.0/app.xapk",
  "class_table": "layouts/classes.tpk",
  "script_table": "layouts/scripts.jsonl.gz"
}
```

`path` 是 APK 或 XAPK，`class_table` 是引擎类布局的 TPK 文件，`script_table` 是 gzip 压缩的脚本布局 JSON lines 文件，可以省略。player data 成为一个资源包 `player`。streaming assets 中的 cue sheet，即 `assets/` 下扩展名为 `.acb` 的文件，成为第二个资源包 `streamingassets`，其条目以它们在 `assets/` 下的路径命名。CRI 文件中只有它们会被某种形式读取：音频形式只用 cue sheet 自身的字节转换，因此 wave bank、工程文件和影片等其他 CRI 文件不读取。客户端还会不经下载、从 streaming assets 加载 Unity 资源包：既有客户端自己的资源包，例如客户端的字体，也有随安装包预先附带的下载资源包，它们保留下载时的文件头。每个这样的资源包都是安装包的一个资源包，名称取其 `AssetBundle` 对象给出的名称，排在前两个之后，按名称排序。安装包的内容是对每个资源包按上述顺序各写一行 `<资源包> <资源包的 SHA-256>` 后取的 SHA-256。版本名为 `<应用版本>-<内容的前 12 位十六进制>`，因此应用版本相同而内容不同的两个安装包是两个版本。

player data 中有许多客户端不按路径加载即显示的精灵，例如称号的默认边框。精灵是客户端安装包的散置类：没有容器路径的精灵同样成为资产，命名为 `player/loose/Sprite/<精灵名>`。客户端还按路径加载材质，而材质使用的贴图常常没有自己的容器路径，例如 Live 中角色脚下的十字影子。因此，没有容器路径的贴图（`Texture2D`、`Cubemap`、`Texture2DArray` 或 `Texture3D`）若被同一资源包中有容器路径的材质引用，同样成为资产，命名为 `player/loose/<类名>/<贴图名>`，例如 `player/loose/Texture2D/shadow`。同名的对象按[命名规则](architecture.zh-CN.md#身份)以 path ID 与序列化文件区分。

区服还可以有 `story` 项，使它有 [story 视图](spec/story-view.zh-CN.md)：`update` 先在 `<区服>/story` 发布含有其剧本的资源包的资产，再更新整个版本。

```json
"story": {}
```

`"only"` 为资源包名前缀的列表，例如 `["character/member/", "event_story/"]`，视图含名称以其中某个前缀开头的资源包，连同它们依赖的资源包；没有它时，取 `episode` 形式查找剧本的那些资源包。列表为空或含有空前缀属于错误。比这一项更早的导出器会拒绝含有它的配置，因此要等读取配置的导出器认识它之后，再给区服加上 story 视图。

## 版本发现

客户端身份的候选为：配置（给出应用版本、应用哈希、资源版本与资源哈希）、外部的当前版本信息源、上一次完整运行的客户端身份；应用版本相同时以配置为准。候选按应用版本从新到旧依次尝试，采用第一个经该区服的版本接口确认者。以 `force` 设定时，配置是唯一的候选。

信息源是一份 JSON 文档，字段为 `appVersion`、`appHash`、`assetVersion`、`assetHash` 与 `multiPlayVersion`，可以放在 `production_<platform>` 之下。对于分发路径以资源包版本为键的区服，若版本接口不识别应用版本 `x.y.z`，则改以 `x.y.0` 重试。以 `force` 设定的值视为固定值，在被移除之前不会被版本发现替换，可用于回滚。各区服独立检查，一个区服的失败不会延误其他区服。

## 版本身份

区服的状态分三部分，各自决定不同的事。

| 部分 | 字段 | 变化时 |
|---|---|---|
| **资产身份** | `cp`：asset version、asset hash、profile 与资源主机哈希。`nuverse`：分发路径所用的应用版本与版本端点返回的值。`client`：安装包的 player settings 给出的应用版本，以及安装包的内容 | 清单与资源包的地址改变，因此重新读取清单并运行 P1 至 P3 |
| **数据表身份** | 数据表修订号：转储仓库的提交号，或 `dir` 来源的文件哈希 | 只有数据表的记录可能不同。已存储的资源包及其索引被重用，只有记录发生变化的资产重新求值 |
| **客户端身份** | 应用版本、应用哈希与多人游戏版本 | 随版本记录，没有资产依赖它。`cp` 的资源主机哈希要凭它查询，所以资产身份经由它读取 |

已提交的版本由资产身份与数据表身份共同命名，因此只更新数据表也是一个新版本，并与上一版本共享所有未受影响的产物。

## 声明哈希与内容哈希

清单的每一行声明一个资源包哈希（`cp` 为 `hash`，`nuverse` 为 `crc`）以及大小等其他字段。它们与标识已存储输入的 SHA-256 是两类不同的哈希：

- **声明哈希**决定资源包是否重新获取。声明哈希与上一次运行相同的资源包不会重新下载，沿用已存储的字节与索引。声明哈希不变时其余声明字段也可能变化，因此只记录、不比较。
- **内容哈希**是导出器在字节到达时算出的 SHA-256。下载之后的一切都以它标识资源包。

声明哈希是标签，不是文件内容的摘要。声明哈希相同的资源包，在不同版本的路径下可能返回不同的字节（包括流式数据），声明哈希不同的资源包也可能包含完全相同的对象。因此运行时不会重复下载来比较，增量工作依据对象及其所在资源包的资源条目的内容，见[管线](pipeline.zh-CN.md#不变式)。

## 凭据

清单与接口响应均经过加密。解密所用的密钥、加密 CRI 音视频所用的密钥，以及日服所用的访客账号，均属于**密钥**。

- 每个密钥都有一个名称，其值读取自同名的环境变量，或读取自仓库以外的密钥文件。
- 密钥的值永不写入日志、报告、目录或资产文档。报告只记录所用密钥的名称，不记录其值。
- 访客账号由部署方通过 `sekai-exporter account` 创建一次，此后作为密钥保存并复用。运行过程中不创建账号。`cp` 区服若给出密钥名 `secrets.account` 和地址 `urls.account`、`urls.login`，资源版本来自该账号的登录结果。
- 配置中只记录每个密钥的名称，其值须由使用者从自己的客户端取得，并写成十六进制。
- `secrets.hca` 可选，指定加密 HCA 音频的密钥名。密钥是一个 64 位数，写成 1 到 16 位十六进制数字。音频转换器用它和每个 cue sheet 中存的子密钥解密。没有它时，加密音频报告错误 `missing_key`。

## 网络

每个来源均可配置代理（HTTP 或 SOCKS）、并发上限、连接池个数、速率上限、带退避的重试与主机轮换。

`connections` 默认为 1，是连接池的个数，请求轮流使用这些连接池。支持 HTTP/2 的主机从每个连接池得到一条连接，并在这条连接上并行传输多个请求，因此只有一个连接池时，来自该主机的所有下载共用一条连接；只支持 HTTP/1.1 的主机无论如何都为每个在途请求建立一条连接。单条连接跑不满线路时（例如经由远处的代理），多开连接能传得更多：`"concurrency": 64` 配合 `"connections": 8` 时，支持 HTTP/2 的主机得到八条连接，每条约承载八个下载。一条连接也可能慢到每秒只有几 KB，而到同一主机的新连接却很快。在途下载不超过八个时（例如一批下载的末尾），10 秒内收不到 512 KiB 的下载即视为停滞。在途下载更多时，每个下载只分得连接的一份带宽，因此只有当一个下载 10 秒内收不到 512 KiB、且不到其份额的八分之一时才视为停滞，份额是这段时间内所有下载收到的字节数，除以这段时间开始时与结束时在途下载数中较大的一个；因线路本身慢而全部变慢的下载不受影响。停滞的下载会被断开，此后的请求在每个连接池里都改用新连接，这个下载按重试规则再试。重试用尽后，若资源包的下载仍以再试可能改变的方式失败（连接失败、停滞或被截断，或主机回应 408、429 或 5xx），它在 30 秒后重新下载，若仍失败，再过两分钟后再下载一次，其间其他下载在获取的其余槽位中照常进行；此后仍失败才算失败，这会使该版本不完整。一次运行最多以这种方式重新下载 16 个资源包，因此当来源对每个资源包都失败时（例如代理已不可用），此后的资源包会立即失败。

清单不提供内容摘要。导出器核对每个资源包的长度（`nuverse` 对照声明的大小，`cp` 声明的大小并非下载内容的大小，因此对照响应长度），并记录其 SHA-256。

## 输入 store

`update` 将其取得的资源包记录在 `<输出目录>/inputs` 中，这是一个以每个资源包的 SHA-256 命名的内容寻址 store，再次需要某个资源包时从那里读取。上一个版本的资源包及其内容和所含文件保存在[区服的状态](publishing.zh-CN.md#区服的状态)中，因此声明哈希未变的资源包既不重新下载，也不重新读取。[`gc`](publishing.zh-CN.md#回收垃圾) 删除没有任何区服最近一次取得的资源包。**输入 store 包含游戏数据，必须设为私有**，不得与输出一同发布。
