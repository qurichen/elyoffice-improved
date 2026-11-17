# 平台状态

口径为当前 fork 的 R38 便携候选包。已验证表示该平台上的对应应用满足 [Windows alpha 放行标准](WINDOWS-ALPHA.md) 中同等范围的验收。部分表示有可核对的当前候选证据。历史证据另列，不代替候选验证。

| 应用 | Windows | macOS | Linux |
| --- | --- | --- | --- |
| ElyDoc | [部分](R38-DOC-SAVE-RECOVERY.md) | [未验证](#macos) | [未验证](#linux) |
| ElyTable | [部分](R38-WINDOWS-BASELINE.md#放行检查) | [未验证](#macos) | [未验证](#linux) |
| ElyShow | [部分](R38-WINDOWS-BASELINE.md#放行检查) | [未验证](#macos) | [未验证](#linux) |
| ElyPDF | [未验证](#windows-pdf) | [未验证](#macos) | [未验证](#linux) |

Doc 和 Table 的[公开样本往返验证](R38-PUBLIC-CORPUS.md)补充了 12 份真实格式样本的证据。[独立修复候选](R38-WINDOW-EXIT-FIX.md)通过 Table 无效窗口句柄回归及公开样本复验。Doc 拒绝覆盖的意外退出仍待定位。

## Windows PDF

PDF 独立于本次三件套放行。历史整仓检查因缺少 `libmupdf.lib` 中断，详见[源码审计](../source-audit-20261028.zh-CN.md#修复后验证)。需在干净 Windows 构建并验证独立 PDF 包。

## macOS

[历史兼容清单](../compatibility.md)记录 0.1.8 在 macOS arm64 的用例。R38 未在 macOS 构建或运行。

## Linux

仓库保留 [Linux 打包](../../packaging/linux/package.sh) 和 [包验证脚本](../../tests/scripts/linux-packages.sh)。R38 未在 Linux 构建或运行。
