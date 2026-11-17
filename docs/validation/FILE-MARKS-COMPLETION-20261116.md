# 文件标记扩展：收尾记录（2026-11-16）

**状态：保留阻塞，未完成验收。** 用户选择“先收尾，保留当前阻塞”后，停止产品代码修改；没有提交、推送、回退或改写历史。最新目录安全锁导致Windows副本发布失败，不能使用此前候选的成功结果代替当前源码通过。

## 版本和证据位置

- 工作区：`<LOCAL_WORKSPACE>/ely-2b-batch`；分支`review/2b-batch`；HEAD `6fc8a8654f027027317a7a8638fb8a4149935001`。本批无新提交。
- 本机证据根目录（下文简称E）：`<LOCAL_WORKSPACE>/file-marks-completion-20261116`。日志、截图、样本、产物均实际生成，不是示意图。
- 原有40份未提交文件逐字节备份：`E/baseline/`、`E/baseline-manifest.json`。本批没有删除原有文件，Trace等无关修改未被覆盖。逐文件差异和散列见`E/evidence/closeout-file-inventory.json`。
- 最后成功原生候选：`E:/ElyOfficeBuild/rust-target/release/ely-doc.exe`，39893504字节，2026-11-16 18:49:12 UTC；SHA256 `b87f29b8b473377d1bb8ca1ea5613bfb4944bc35b26ecc7f0ea799d12b84b71c`。
- 该候选早于最新目录锁、公式字段保护、PDF正文EOF处理、2GiB Job限制及长目录起点修复；当前源码没有重新构建为已验收发行版本。安装包、用户常驻程序和GitHub均未更新。

## 代码入口及实际范围

| 能力 | 入口（仓库相对路径及行号） | 范围与限制 |
| --- | --- | --- |
| 文件分发/读取 | `crates/ely-files/src/inspection/file.rs:43` | TXT/FODT及DOCX/ODT/PDF/PNG/JPEG/WebP；文件路径不传给Python，传入快照字节。WebP只有实现路径，未做格式实测。 |
| 二进制快照与选择 | `crates/ely-files/src/inspection/binary.rs:71`、`:95`、`:145` | 统一发现/属性编号、明确选择、预览、完整源快照复核、另存副本。当前发布被目录锁阻塞。 |
| 后台协议/生命周期 | `crates/ely-files/src/inspection/worker.rs:33`、`job.rs:7` | JSON/base64、绝对运行库配置、90秒超时、取消及Windows Job。最新2GiB Job限制仅源码/测试构建，未做内存极限注入。 |
| 路径防护 | `crates/ely-files/src/inspection/paths.rs:8`、`:38` | 拒绝符号链接/重解析点，固定祖先目录；新增禁止目录写共享能挡写句柄，但与发布冲突。 |
| DOCX/ODT | `scripts/file-marks/marks_package.py:18`、`:136`、`:171`、`:203` | DOCX根关系定位核心/扩展/自定义属性；ODT meta.xml直接及自定义字段；逐节点/字符修改，保留部件、关系、内容类型、清单、命名空间。仅过渡版OOXML命名空间、标准正文路径。 |
| PDF | `scripts/file-marks/marks_pdf.py:42`、`:108` | Info字典和根XMP字段；pikepdf完整非增量重写；比对未选字段、页数、非元数据流和实际trailer历史；不清理PDF正文。 |
| 统计方案 | `scripts/file-marks/marks_detectors.py`、`marks_kgw.py:17`、`:33` | 显式登记的本地后端接口，KGW simple_1/GPT-2/CPU配置；不做风格或通用AI来源判定。 |
| 图片 | `scripts/file-marks/marks_picture.py:16`、`:43`、`:63`、`:83`；`marks_pixels.py:34` | 顶层元数据、离线C2PA、OCR/图形候选、指定DWT-DCT载荷。只读，不改像素，不自动处理文档内媒体。 |
| ElyDoc面板 | `apps/ely-doc/src/filemarks/entry.rs:39`、`backend.rs:15`、`:38`、`save.rs:4`、`:16` | 检查、字段选择、异步预览、方案控件、另存副本。暗色对比及固定操作按钮已在原生候选验证；长目录起点修复只有单元测试，尚未完成新候选UI复测。 |

检查默认只读、选项默认不选。作者、版权、引用和来源不静默删除。数学、修订、连接符、变体和双向控制符保守只读；最新又保护复杂DOCX域及ODT表达式缓存文本。预览列所选节点/字段原值；放弃副本即可撤销，原文档不改，不承诺Ctrl+Z撤回已导出文件。

附件、图片内部元数据、PDF页面级元数据、批注/修订、自定义XML及样式不属于顶层清理范围。未触及ZIP部件的解压字节保持；修改XML可规范化引号/声明。PDF对象编号和trailer ID可变化。密码/加密声明、签名结构、文档保护会拒绝清理，不代表完成了密码学签名真实性审计。

## 最新阻塞（必须先解决）

`paths.rs`将目录句柄共享从读写改为只读，目的是阻止既有/新建写句柄在检查后修改重解析点。安全断言通过，但`recovery/restore.rs`复用的`NamedTempFile::persist_noclobber`最终发布在Windows返回共享冲突（os error 32）。**未改恢复或普通保存的实现。**

- `directory-reparse-lock-red.log`：旧锁允许目录写句柄，20项中19过/1败，证明原风险断言有效。
- `directory-reparse-lock-green.log`：安全锁测试变绿，但文件库20项17过/3败；TXT与DOCX发布失败，发布之后的内容断言没有执行。ODT/PDF在相同循环中未继续，不能写成当前源码已过。
- `long-picker-green.log`：ElyDoc6项4过/2败；长目录起点纯测试通过，TXT/复杂包发布在同一冲突处失败。
- 没有放宽安全断言、删除功能入口、清理失败日志或将旧候选重新标成当前版本。按仓库重复失败停止规则及用户选择，保留失败状态，不再试改。
- 后续需先评审安全发布设计：固定目录与临时文件身份，避免基于路径的替换/重解析窗口，并继续拒绝已有目标。具体Windows句柄API、权限与同卷语义尚未确认，本批没有实现或验证替代方案。

## 实际测试结果（分层，不合并计数）

| 运行/日志（E/logs下） | 实际结果 | 对应版本与含义 |
| --- | --- | --- |
| `formats-red.log` | 缺少实现导入失败 | 最初格式测试红测 |
| `python-final-17.log` | 17过/0败 | 加密ODT先识别清单，密文不再误判为损坏 |
| `formula-eof-red.log` | 1失败、1错误 | 复杂公式字段可选；正文合法EOF导致误判 |
| `formula-eof-green.log` | **19过/0败** | 最新Python格式/保护/检测条件测试；仍要求旧PDF canary消失、trailer无Prev，正文EOF文字保留 |
| `files-final-utf16.log` | 19过/0败 | **目录锁加强之前**；实际275–276 UTF-16单元路径、正常复制/重开、拒绝原件/硬链接/同名/取消/重解析点 |
| `directory-reparse-lock-green.log` | **17过/3败** | 最新文件库，当前发布阻塞 |
| `doc-final-panel.log` | 5过/0败 | 目录锁加强之前；复杂DOCX/ODT的LOK重开和异步预览 |
| `long-picker-green.log` | **4过/2败** | 最新ElyDoc，当前发布阻塞；起点处理测试通过不等于原生保存已过 |
| `controlled-network.log` | 27过/0败 | 受控HTTP、选区、凭据绑定、响应丢弃、重定向、失败不重试、真实60秒超时；后续未重跑 |
| `cli-formats.log` | 六个样本通过 | 目录锁加强之前，DOCX/ODT/PDF各最小+复杂；原件散列、所选清理、未选属性/媒体、独立解析、空操作幂等 |
| `longpath-artifacts.log` | 三种格式通过 | 目录锁加强之前，真实291–292 UTF-16单元目录，独立解析器直接读长文件名，同名被拒绝 |
| `clippy-files-final.log` | 严格检查通过 | 早于最新目录锁/Job/公式改动，不能称为最新源码Clippy通过 |
| `clippy-doc-final.log` | 失败 | 既有`ely-office/src/save.rs:438`参数数目警告 |
| `clippy-doc-scope-only.log` | 失败 | 既有metadata/transcribe模块unit值绑定警告；未修改、未allow压制 |
| `rustfmt-readonly.log` | exit 1，有差异 | 只读检查，没有应用重排；自动排版曾被安全审查拒绝 |
| `final-git-diff-check.txt` | exit 0；Cargo.lock换行警告 | 只覆盖Git已跟踪差异，不能等同于全部未跟踪文件通过 |

例：`中[U+200B]文[U+00A0]x 👩[U+200D]💻`只选前两项后为`中文 x 👩[U+200D]💻`；连接符保留。真实UI DOCX测试明确选作者测试字段及一处U+200B，其他属性保留；ODT只选一处U+200B，作者保留；PDF只选Info Author，**未选XMP里相同值刻意保留**，不冒称整文件消失。

PDF历史测试另同时选择Info/XMP canary，要求输出不含旧canary，独立解析对象/流也不含，且没有Prev历史链；这不同于保留未选XMP的UI测试。

## 检测器：公开参考和对照

| 项目 | 实际配置与结果 |
| --- | --- |
| KGW | 固定`jwkirchenbauer/lm-watermarking`提交`82922516930c02f8aa322765defdb5863d07a00e`的参考生成/检测代码；GPT-2公开模型固定`607a30d783dfa663caf39e06633721c8d4cfcd7e`；Torch 2.15.0+cpu、tokenizers 0.22.2；gamma .25、生成delta 2、simple_1、公开种子15485863、重复二元组去重、z阈值4、至少64不同二元组。 |
| 文本对照 | 3个参考生成正样本、3个无偏置对照，误报0/3、漏报0/3；仅限这6份样本。实际保存CRLF字节与参考z统计一致，见`evidence/kgw-controls-persisted.json`。最初生成阶段比较的是内存LF文本，换行影响分词，不能混用分数。 |
| 文本原生UI | 实际文件`kgw-0-marked.txt`204 token、194不同二元组、109绿命中，z≈10.0312、阈值4；掩码种子输入及结果截图在`native/final-long-docx/`。 |
| 适用条件 | 只验证英语与CPU randperm配置，不能推广到GPU生成配置、其他分词器/语言或服务。界面没有完整的生成设备/语言协商，不能可靠识别所有配置不匹配；这是未完成项。 |
| DWT-DCT | `ShieldMnt/invisible-watermark`固定`68d0376d94a4701ed240af0841ec12e00676e325`；Haar/4×4/scales[0,36,36]；已知载荷454c5931，阈值31/32。两份公开原图及参考编码副本共4份，误报0/2、漏报0/2，解码与固定参考一致。原生peppers带标记样本31/32。 |
| 无法判断 | 缺种子、缺载荷、短文本、重复文本、未知方案、小图等返回unable，而非未发现。缺依赖和分词器检查在实现中，未逐一故障注入。 |

不提供风格水印、通用AI来源判断、统计水印清除或像素修改。结果不能推广到Claude、ChatGPT、Gemini、SynthID、Stable Signature等。最小样本实验不是独立的大规模有效性验证。

## 图片与离线证据

- Pillow 13.0.0读实际元数据，C2PA SDK 0.39.0读来源凭证；RapidOCR/PP-OCRv3与OpenCV只给文字/图形候选框，`watermark_asserted=false`。
- `evidence/image-offline.json`：Python socket守卫观察0次网络尝试；C2PA原生SDK明确allowed_network_hosts=[]、remote_manifest_fetch=false、ocsp_fetch=false。**没有做OS级抓包**，不把Python守卫说成全部本机进程零网络证明。
- C2PA公开C.jpg显示manifest_present/Valid，同时明确`signingCredential.untrusted`；Valid不等于受信任作者。cloud.jpg/cloudx.jpg离线返回unable，没有伪造远程验证。
- 原生界面实际展示OCR框[133,78,466,97]和图形候选；原图不改，产品无像素编码器。PNG/JPEG已跑样本，WebP未做。

## 原生窗口、长路径和失败现场

均为**原生UI自动化**，不是用户真人验收。截图使用真实拥有窗口，未生成/重绘伪造UI。

- `native/docx-fixed/`、`odt-flow/`、`pdf-flow/`：打开→检查→选择→预览→另存→关闭；对应`*-output-reopen/opened.png`为独立应用重开。DOCX另测取消、重复操作和损坏PDF错误提示，进程退出码0。
- `evidence/native-output-verification.json`：三个原生副本与精确选择计划一致，源文件SHA256与操作前记录一致，python-docx/odfpy/pypdf独立重开；此证据属于目录锁加强前候选。
- PDF在ElyDoc/LibreOffice导入预览中能渲染，但会提示Word样式/字数/导航接口不适用；复杂导入出现未保存状态，测试明确选择Don't Save，未覆盖原PDF。不是ElyPDF完整功能验收。
- `evidence/native-cancel.json`：关闭前真实观察到Python、子Python、conhost；应用exit 0，随后三者均无残留，原件散列不变。截图`close-during-running-backend.png`显示运行中。只验证了检测期间关闭，不是清理发布阶段强杀验证。
- 长路径库测试真正用UTF-16计数，旧日志曾把OsStr长度写成UTF-16，已修正计数并保留重跑记录。独立解析器实际长文件名与原生DOCX/ODT重开已做。
- 系统文件名框完整粘贴291单元路径只保留259，失败保留于`evidence/long-picker-truncation.json`。地址栏可进入原目录，但系统显示8.3别名；通过GetLongPathNameW展开后严格比对完整目录和短文件名，原生PDF检查成功。没有改输入限制、创建别名、放宽目录一致性或修改系统策略。不能推广到无8.3别名的卷。
- 长目录另存初始化返回0x80070057，见`native/long-dialog-pdf/long-save-main.png`。新增只在文件标记面板使用的上级目录起点与明确提示，纯测试通过；**由于后续目录锁阻塞，修复后的原生长目录另存未做**。
- 极简ODT曾使LOK等待；保留`samples/odt-engine-waiting-original-fixture.odt`。标准ODF库生成复杂样本通过，不据此推定等待根因已解决。等待worker被测试方手动终止，不能记为自发崩溃。

## 网络服务及未做项

受控HTTP验证包括只发送确认选区、不带文件路径、显式授权头、地址变化后的凭据绑定、拒绝重定向、不自动重试、真实60秒超时、关闭预览后丢弃响应。响应丢弃不等于立即中断已发连接；后者未实现。凭据仅使用明确测试值，未读取或打印用户真实密钥。

| 未完成/未验证 | 缺失条件或最短补验 |
| --- | --- |
| 当前发布回归 | 先评审目录/文件句柄安全发布方案，再改实现、红绿测试、全链路重开；本批已停止，不用旧成功替代。 |
| 真实HTTPS/模型联调 | 无专用服务凭据；需用户在应用配置测试端点/模型/凭据，以自制选区发一次真实请求并核对服务端记录，不在聊天粘贴密钥。 |
| SMB/真实远端文件路径 | 本机`\\localhost\C$`不可访问；没有创建共享或更改策略。需一个获授权测试共享和相应访问条件，验证断开/只读/失败及重开。 |
| OneDrive按需文件/EFS | 未做实机路径测试；重解析点会被保守拒绝。需专用试用副本及明确存储条件，不能据普通NTFS通过推断。 |
| 真人操作、辅助技术 | 未做；需用户实际执行下述清单并反馈，不能自动打通过。 |
| macOS/Linux、发行包 | 未编译；未验证第二套全新运行库安装，未生成新安装包或完整发行SBOM。 |
| 更多安全/恢复注入 | 未做清理发布阶段强杀/断电、Job内存上限故障注入、更多PDF外部流/复杂签名与内嵌元数据样本；本批不声称全面安全认证。 |

## 来源、许可及分发状态

watermarks-remover固定`5a62be6338d2812372b1da440e55c82922f97d53`，MIT；调查其实现、依赖和LICENSE，未复用会删除整个属性/customXML部件或自动改媒体的批量清理器。DOCX/ODT/PDF选择性逻辑原生实现；KGW算法适配Apache-2.0参考，DWT-DCT解码适配MIT参考。

保留完整MIT/Apache许可及KGW修改NOTICE；依赖wheel自带许可复制至LICENSES/file-marks-runtime，实际版本、源码URL和文件散列记于docs/file-marks-runtime-inventory.json及E/evidence安装报告。pikepdf/MPL、qpdf/Apache及其他独立许可不被改成AGPL；本仓库自有代码继续根AGPL。二进制分发仍需对应完整源码、构建资料、修改通知和各依赖义务。**新运行库尚未整合进发行包，不能称整体发行许可审计已完成。**

## 实际执行命令与复查

工作区内Cargo全部由`E/cargo.ps1`调用`scripts/t.ps1`，日志逐次存档。没有执行全工作区测试。

```powershell
# 在E目录，helper固定工作区和原有工具链/引擎
./cargo.ps1 -Task test-files -Tag files-final-utf16
./cargo.ps1 -Task test-doc -Tag doc-final-panel
./cargo.ps1 -Task test-network -Tag controlled-network
./cargo.ps1 -Task build -Tag candidate-final-logging-encryption
./cargo.ps1 -Task test-files -Tag directory-reparse-lock-red
./cargo.ps1 -Task test-files -Tag directory-reparse-lock-green
./cargo.ps1 -Task test-doc -Tag long-picker-red
./cargo.ps1 -Task test-doc -Tag long-picker-green
./cargo.ps1 -Task clippy-files -Tag clippy-files-final
./cargo.ps1 -Task clippy-doc -Tag clippy-doc-final
./cargo.ps1 -Task clippy-doc-only -Tag clippy-doc-scope-only
# Python隔离运行库，无自动模型下载
E:/ElyOfficeBuild/file-marks-runtime-20261116/Scripts/python.exe -B -X utf8 -m unittest discover -s tests/scripts/file_marks -p 'test_*.py' -v
# 以下脚本在E目录
E:/ElyOfficeBuild/file-marks-runtime-20261116/Scripts/python.exe -B -X utf8 ./validate_reference.py
E:/ElyOfficeBuild/file-marks-runtime-20261116/Scripts/python.exe -B -X utf8 ./check_persisted_text_controls.py
E:/ElyOfficeBuild/file-marks-runtime-20261116/Scripts/python.exe -B -X utf8 ./check_images_offline.py
E:/ElyOfficeBuild/file-marks-runtime-20261116/Scripts/python.exe -B -X utf8 ./validate_cli.py
E:/ElyOfficeBuild/file-marks-runtime-20261116/Scripts/python.exe -B -X utf8 ./verify_native_outputs.py
E:/ElyOfficeBuild/file-marks-runtime-20261116/Scripts/python.exe -B -X utf8 ./longpaths.py
./readonly_directory.ps1
./cancel_native.ps1
./native_action.ps1 -Action start -Name docx-fixed -Path ../ely-2b-batch/tests/fixtures/file-marks/complex.docx
./finish_long_picker.ps1
```

原生过程为多次`native_action.ps1`的click/picker/type/scroll/capture/close调用，参数及事件时间见脚本、截图命名和各profile/ely-doc/ely.log。早期自动化调试失败未删除：正斜杠文件名无效、读取共享方式不合适、长目录8.3显示与字符串不同；最终对应结果单列，不倒填为早期通过。

只读Git审计：status、rev-parse HEAD、branch --show-current、diff --numstat、diff --check；没有git add/commit/push/reset/clean/stash或Git配置修改。具体逐文件数量与增删行数见E/evidence/closeout-file-inventory.json；累计生产差异已超过80行，依据此前用户明确许可连续多个步骤，不以单提交拆分规避限制。

## 真人验收清单（全部待用户反馈）

只使用试用副本；当前发布阻塞修复前不进行清理交付验收。修复后依次：打开自己的DOCX/ODT/PDF；查看明确范围和属性位置；只勾一项并核对预览；先取消再另存新文件；确认原件与未选内容；关闭并重开副本；长目录从地址栏进入；检查错误提示；后台处理中关闭窗口。每项记录用户、日期、文件类型与结果，未反馈不能标“真人通过”。
