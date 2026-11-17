# R38 Windows 公开样本往返验证

2026-11-07，Windows x64，175% 缩放（168 DPI）。使用[首轮基线](R38-WINDOWS-BASELINE.md)的同一个便携包，三次语料运行前后核对了包内 4,907 个文件。样本均来自 [LibreOffice 公开测试库的固定提交](https://github.com/LibreOffice/core/tree/8221e31b3ac356a1623c672912a3d2b492f7e3d1)，用 Git blob 和 SHA-256 核对。每次将样本复制到独立目录，用 Ely 打开、同格式另存、关闭，再用新的用户资料目录重开，最后独立读取文件结构。测试使用公开副本。

首跑 12 份均完成往返，初版比较器报 3 份匹配、9 份待复核。补充了脚注及页眉绑定、表格格式和段落属性等检查后，复跑 11 份完成往返，其中 4 份检查项匹配、7 份存在待复核差异。另 1 份在保存成功后关闭窗口时崩溃。

| 应用 | 公开样本 | 加强检查的结果 |
| --- | --- | --- |
| Doc | `bad-heading-indent.docx` | 标题缩进检查项匹配 |
| Doc | `ThemeColorInHeading.docx` | 标题直接段落属性、页眉页脚距离变化 |
| Doc | `table-in-footnote.docx` | 脚注新增空段落，页眉页脚距离及段落属性变化。脚注表格网格保留 |
| Doc | `SimpleFirst.docx` | 首页与默认页眉文本保留，新增空的偶数页页眉绑定，段落属性变化 |
| Doc | `inline-endnote-and-footnote.docx` | 页宽相差 2 twip，页眉页脚距离及段落属性变化 |
| Doc | `floattable-heading-split.docx` | 段落对齐及间距的显式属性变化 |
| Table | `basic.xlsx`（共享公式） | 共享公式展开为逐格公式，检查到的缓存结果一致 |
| Table | `hidden_sheets.xlsx` | 工作表顺序、可见性及其他检查项匹配 |
| Table | `tdf144642_RowHeight_28.35pt_SavedByExcel.xlsx` | 行高及其他检查项匹配 |
| Table | `testDrawCircleInMergeCells.xlsx` | 保存后关闭崩溃。独立核对已写文件，检查项匹配。该样本独立复跑 3 次，均完成往返并匹配 |
| Table | `tdf165180_date1904.xlsx` | 1904 日期系统和序列值保留，日期格式字符串的标点转义写法变化 |
| Table | `bar_chart_simple.xlsx` | 图表数据引用及其他检查项匹配 |

完成往返的 Doc 样本正文段落文本、正文表格网格及段落样式名称一致。完成比较的 Table 样本中，已核对的单元格值、类型及公式缓存结果一致。这里的匹配仅指独立比较器覆盖的字段。差异仍需按固定字体做渲染对比，Show 的公开样本、个人文件、长文档和完整 OOXML 特性仍待验证。

## 保留的失败

后续修复和独立候选复验见 [R38 Windows 关窗异常修复与复验](R38-WINDOW-EXIT-FIX.md)。

- Table 在 `saved.xlsx` 写入并报告成功后关闭窗口。AccessKit Windows 0.34.0 的 UI Automation 回调在 `ClientToScreen` 收到 `0x80070578`（无效窗口句柄）后终止进程。失败那次没有进入重开步骤。相同样本的 3 次成功对照已分别保留，触发条件仍待定位。R19 同错误码的旧记录来自另一条调用栈。
- 合成保存流程的回归中，Table 和 Show 通过，Doc 在拒绝覆盖阶段意外退出。现有日志未给出退出原因。原目标文件与合成种子的散列一致。Doc 单独复跑通过拒绝覆盖并完成 DOCX、ODT 重开。这次退出和上面的 Table 崩溃分别跟踪。

## 复跑

使用[基线脚本](../../tests/scripts/windows-alpha-baseline.ps1)的语料模式。输入为 1–20 条样本记录组成的 JSON 数组，每条包含 `id`、绝对 `path` 和 `sha256`。脚本校验副本散列并拒绝带宏、外部链接、嵌入对象或超出预检限制的包。退出码 0 表示已检查项匹配，2 表示有差异待复核，1 表示运行失败。比较器的 5 项独立测试通过，覆盖换行、脚注和页眉绑定、表格值类型及公式丢失、危险样本拒绝。

```powershell
pwsh -NoProfile -File tests/scripts/windows-alpha-baseline.ps1 `
  -Bundle $candidate -ManifestSha256 $candidateManifestHash `
  -OutputDirectory $evidenceDirectory -TemporaryDirectory $scratchDirectory `
  -CorpusManifest $manifest -Python $python
```

本机证据位于 `.work/windows-corpus/`。样本清单为 `manifest.json`。首跑为 `windows-alpha-e8ea15b0/`，加强检查为 `windows-alpha-5b2f0ed8/`，Table 三次对照为 `windows-alpha-e779effa/`。失败输出的独立比对为 `merged-crash-saved-compare.json`。合成保存流程报告位于 `standard-regression/`，Doc 对照位于 `standard-doc-retry/`。
