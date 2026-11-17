# 验证索引

[平台状态](STATUS.md) · [Windows alpha 放行标准](WINDOWS-ALPHA.md)

[R38 Windows alpha 首轮基线](R38-WINDOWS-BASELINE.md)汇总候选包的通过项、失败和待验证项。

[R38 Doc 保存、重开和恢复补充验证](R38-DOC-SAVE-RECOVERY.md)记录同包追加的个人版安全检查。

[R38 公开样本往返验证](R38-PUBLIC-CORPUS.md)记录首批 12 份 DOCX/XLSX 的结构差异、异常退出和复跑结果。

[R38 Windows 关窗异常修复与复验](R38-WINDOW-EXIT-FIX.md)记录无效窗口句柄的修复、独立测试包与 Doc 拒绝覆盖的调查。

## Windows 历史记录

按轮次倒序。每份报告保留当时的构建、通过项、失败和未验证项。当前候选包的结果单独记录。

- R38 [R38 查找和选区替换](../windows-validation-round38.md)
- R37 [Spelling controls and Aptos availability (LOCAL.R37)](../windows-validation-round37.md)
- R36 [Spelling hints, selection actions and variable transcription (LOCAL.R36)](../windows-validation-round36.md)
- R35 [Metadata dates and operation feedback (LOCAL.R35)](../windows-validation-round35.md)
- R34 [Windows document drops and fonts (LOCAL.R34)](../windows-validation-round34.md)
- R33 [LOCAL.R33 — 文档属性与定速抄写 / Document properties and timed transcription](../windows-validation-round33.md)
- R32 [第32轮：普通AI写作与通用来源](../windows-validation-round32.md)
- R31 [第31轮：AI来源与隐藏字符痕迹模式](../windows-validation-round31.md)
- R30 [第30轮：嵌套Windows消息循环的回车路由](../windows-validation-round30.md)
- R29 [第29轮：Windows回车诊断与关闭验证日志](../windows-validation-round29.md)
- R28 [第28轮：XML宏扫描的资源预算](../windows-validation-round28.md)
- R27 [第27轮：打开文件时的宏扫描与内存读取](../windows-validation-round27.md)
- R26 [第26轮：ElyDoc选区翻译与可选模型连接](../windows-validation-round26.md)
- R25 [第25轮：CSV按文本保留导入](../windows-validation-round25.md)
- R24 [第24轮：原生验收日志的分块读取](../windows-validation-round24.md)
- R23 [第23轮：表格分隔符推断与数据保留](../windows-validation-round23.md)
- R22 [第22轮：共用输入布局与光标同步](../windows-validation-round22.md)
- R21 [第21轮：恢复点顺序与时钟回拨](../windows-validation-round21.md)
- R20 [第20轮：恢复索引、保存失败与关闭监听](../windows-validation-round20.md)
- R19 [第19轮：Windows窗口销毁与刷新列表同步](../windows-validation-round19.md)
- R18 [第18轮：表格数据操作保持原始目标](../windows-validation-round18.md)
- R17 [第17轮：共用命令状态与合并确认保护](../windows-validation-round17.md)
- R16 [第16轮：表格合并内容判断](../windows-validation-round16.md)
- R15 [第15轮：Windows 长资料目录启动修复](../windows-validation-round15.md)
- R14 [Windows 第14轮：高缩放图块文字与表格几何](../windows-validation-round14.md)
- R13 [Windows 第13轮：表格与演示原生保存验收](../windows-validation-round13.md)
- R12 [Windows validation: round 12](../windows-validation-round12.md)
- R11 [Windows long-trial validation: round 11](../windows-validation-round11.md)
- R10 [Windows validation: 2026-10-21, round 10](../windows-validation-round10.md)
- R9 [Windows validation: 2026-10-20, round 9](../windows-validation-round9.md)
- R8 [Windows validation: 2026-10-20, round 8](../windows-validation-20261020.md)

## 相关记录

- [上游整合第一批](../upstream-integration-batch1.md)
- [OOXML 排版修复](../ooxml-fidelity-fixes.md)
- [源码审计](../source-audit-20261028.zh-CN.md)
- [第 18 轮后的优化路线](../optimization-path-after-round18.zh-CN.md)
- [Windows 个人使用版改进路线](../optimization-path-personal-windows.zh-CN.md)
- [试用指南](../windows-trial-guide.zh-CN.md)

## Other platforms

Historical macOS evidence is in the [compatibility list](../compatibility.md). The repository retains [macOS](../../packaging/macos/release.sh) and [Linux](../../packaging/linux/package.sh) recipes. Those recipes describe inherited packaging outside the Windows alpha scope.
