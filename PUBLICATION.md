# Source preview / 源码试用版 — 2026-11-17

This source snapshot corresponds to local batch F, commit `81066b640be1366c618e8e51c1c1073323c8c41a`, imported onto the existing GitHub history. Local WIP history and private evidence directories are not published. No installer or stable release is claimed. The separately supplied Windows-only patch has **not** been applied to this snapshot.

本次发布批次 F 的当前源码，保留 GitHub 已有历史；不上传本地 WIP 历史、私人证据目录或未跟踪的压缩包。本次不提供新安装包，不宣称稳定版。用户另行提供的 Windows-only 补丁尚未应用。

## Included / 包含内容

- ElyDoc: file-mark inspection, explicit per-item selection, preview, export to a new copy and revalidation. Supported scopes and conservative read-only cases are in [file-marks.md](docs/file-marks.md).
- DOCX/ODT: supported body characters and individual parsed properties; PDF: selected Info/XMP metadata through a full rewrite. Embedded media and attachments are outside top-level cleanup coverage.
- Images and specific watermark schemes: read-only checks using an explicitly installed local runtime; KGW and DWT-DCT require the matching scheme and parameters. These are not general AI-source detectors and do not promise detector evasion.
- Save-as protection, recovery safeguards, metadata editing, selected-text translation, paced transcription, fonts, spelling, find/replace and selected-paragraph replacement accumulated since the previous public snapshot.
- 中文：增加文件标记检查、逐项勾选、预览、另存副本与重新核验；支持范围内的 DOCX/ODT 字符和属性、PDF Info/XMP 字段，以及只读图片和特定方案检查。保留保存保护、恢复及此前编辑功能。

## Evidence and limits / 证据与限制

These are historical results from the local batch-F checkout, not new test runs during publication preparation:

- `ely-files` inspection group: 19 passed, 0 failed, 1 ignored. Explicitly running the ignored directory-writer guard test still fails. Publication checks passed 20/20 after restoring directory write sharing.
- A clean Windows release build and strict `ely-files --lib` Clippy passed. DOCX/ODT/PDF native UI automation ran source inspect/select/preview/export and separate output reopen; six application exits were 0. Independent output-content checks passed for three formats.
- The combined native verifier failed because worker-exit log records were absent for the DOCX/PDF source runs. Later event-log inspection found no matching application 1000/1001 events; worker lifecycle ordering remains unconfirmed. This is not a passing combined acceptance result.
- PDF imports still show unsupported Word-interface diagnostic toasts. Directory replacement by a local process remains possible between checks and publication; a new copy could land elsewhere. Existing-target overwrite is refused. See [security limits](docs/file-marks.md#安全与限制).
- Function-level formatting differences were reported and not applied. No human acceptance, real external model-service acceptance, complete new long-path native save acceptance, macOS/Linux compilation or stable-release acceptance is claimed.

中文：文件库检查 19 通过、0 失败、1 忽略；被忽略的目录写句柄测试显式执行仍失败。干净 Windows release 构建及文件库严格 Clippy 通过。三种格式的原生 UI 自动化与独立内容核验已有记录，但综合验证器因两次源窗口缺少 worker 退出日志而失败；不将其改写为整体通过。PDF 界面诊断、目录重解析窗口、真人验收及真实外部服务等仍有未完成项。旧安装版本不会因更新源码而自动出现新菜单。

## Publication hygiene / 发布清理

Eleven token-shaped demo/test values and hints in five vendored component files were replaced **only in this publication copy** with clearly invalid `INVALID_EXAMPLE_...` strings. They were UI fixtures, not account credentials. One report's local user path was redacted. Upstream copyright and licence notices are preserved. The already-public self-signed PDF test fixtures remain unchanged and are not production credentials. A full historical secret scan is still pending; this preparation scanned the snapshot, not all history.

Three LibreOffice `.~lock.*#` runtime files containing local machine information and three Python bytecode-cache files were excluded from this publication copy. The original engineering checkout and its files were preserved. Snapshot rescanning found no provider-token/private-key matches or runtime logs; generic example paths used by tests were retained.

Short dummy bearer, Basic-auth and login inputs and their exact expected outputs were also replaced with `INVALID_EXAMPLE_..._DO_NOT_USE` text at the owner's request. No assertions were removed or relaxed. Signup length-boundary and six-digit second-factor fixtures retain their required shapes; these are local UI test inputs, not working credentials.

AGPL-3.0-or-later applies to the fork; third-party notices, source revisions and local adaptations remain in [licence documentation](docs/licenses.md), [file-mark documentation](docs/file-marks.md) and `LICENSES/`. No third-party attribution was removed.
