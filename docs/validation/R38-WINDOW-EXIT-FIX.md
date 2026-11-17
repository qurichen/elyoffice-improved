# R38 Windows 关窗异常修复与复验

原始失败保存在 [R38 公开样本验证](R38-PUBLIC-CORPUS.md#保留的失败)。本轮在独立目录使用公开或合成副本，区分 Table 保存后关窗的崩溃与 Doc 拒绝覆盖时的异常退出。

## Table 关窗修复

保存完成、窗口关闭之后，Windows UI Automation 的回调在查询窗口坐标时，`ClientToScreen` 返回 `0x80070578`。原来的 AccessKit Windows 0.34.0 在此处调用 `unwrap()`，导致回调内崩溃并终止进程。保留 0.34.0 的依赖版本，在本仓库补入对应源码和许可证。窗口句柄失效时，四处使用坐标的回调将 `UIA_E_ELEMENTNOTAVAILABLE` 返回给调用方。其他系统错误继续传回调用方。见[本地补丁说明](../../vendor/accesskit-windows/ELY-PATCH.md)和 [Windows UI Automation 错误码](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-error-codes)。

定向测试使用一个真实的隐藏 Win32 窗口。销毁前检查窗口坐标，销毁后用同一窗口句柄调用原逻辑，复现 `0x80070578` 和 panic。补丁逻辑返回元素不可用，测试通过。旧逻辑对照只替换测试副本中的坐标处理，保留测试所需的返回类型。离线测试副本跳过了需要额外下载 winit 的上游子类窗口测试，定向测试和实际应用构建均使用此次修补的坐标处理。

## 修复候选复验

Windows x64，175% 缩放（168 DPI）。使用锁定依赖离线重建 Doc、Table、Show，保留原候选包中的 worker 和 LibreOffice 内核。独立测试包位于 `E:/ElyOfficeBuild/qa-window-exit/candidate`，清单 SHA-256 为 `9B9BDA6E03396D768919200C1DA98245471159E252D719382B2A6321FFFA49A4`。运行前后核对了测试包内 4,909 个文件。

12 份原公开样本均完成打开、另存、关闭和重开，打开时的日志均记录无障碍功能已激活。5 份检查项匹配，7 份待复核差异与原记录相同。原样本和已另存文件的散列分别在往返前后核对一致。之前失败的合并单元格样本另复跑 3 次，均完成往返，所查字段匹配。

标准基线的 11 组检查全部通过。Doc、Table、Show 的保存和重开通过，Doc 和 Table 的合成恢复通过。三个应用各完成 17 次普通关闭，共 51 次。

## Doc 拒绝覆盖

Windows 错误记录将原始两次退出均记录为 `0xc0000409`。Table 子代码为 `0x7`，与应用主动终止一致。Doc 子代码为 `0xA`，表示间接调用的控制流保护检查失败，故障模块记录为未知。当前证据将两种故障分开跟踪。Doc 原始报告号为 `bca23f8b-110a-4588-9c96-af1ec9cc6199`，Table 原始报告号为 `18aacd79-f9c5-4c22-887f-c3d6d8439d34`。

冻结 R38 的 Doc 另存流程复跑 10 次，6 次完整通过，1 次在拒绝覆盖阶段以 `0xc0000409` 退出，3 次通过拒绝覆盖但在关闭时超过测试设定的两秒子进程退出时限。复现的异常退出对应报告 `3c15fb9b-6cda-4014-bcbf-d60605e97d4b`，仍为子代码 `0xA`。10 次原目标文件的散列均与合成种子一致。测试脚本现记录拒绝覆盖各步骤及异常退出码，便于后续区分确认框、取消另存窗口与应用关闭。已保存的报告尚无可定位 Doc 调用点的调用栈。

修复候选的标准 Doc 保存流程通过。后续独立复跑 4 次，2 次完整通过，2 次以 `0xc0000409` 退出，Windows 均记录子代码 `0xA`。两次失败都发生在确认框消失后，脚本向另存窗口直接发送关闭请求，等待取消回执期间。4 次原目标文件的散列均保持一致。

同一候选交替运行两种操作，各 5 次。用 `-OverwriteCancelButton` 等待原生取消按钮可用后点击，5 次均完成取消、保存和重开。直接发送 `WM_CLOSE` 的 5 次中，2 次完整通过，1 次再次在取消阶段异常退出，2 次在之后正常关闭主程序时超过子进程退出时限。10 次原目标散列一致。发生异常时，测试已观察到另存窗口启用。现有证据将已观察到的退出缩小到直接关闭路径，真实点击另存窗口右上角关闭的表现和具体失效调用仍待定位。

## 本机证据

### 2026-11-08 标题栏关闭命令对照

使用同一冻结候选及合成副本，分别发送 `WM_SYSCOMMAND / SC_CLOSE` 和 `WM_CLOSE`。前者覆盖标题栏关闭按钮触发的系统命令处理阶段。两组均保留覆盖拒绝确认、取消回执及目标散列检查。另存窗口的实际鼠标命中及按键阶段另行验证。见 [Windows 系统命令说明](https://learn.microsoft.com/en-us/windows/win32/menurc/wm-syscommand)。

| 关闭方式 | 完整通过 | 取消阶段异常退出 | 取消成功后主程序退出，子进程超时 |
| --- | ---: | ---: | ---: |
| 标题栏系统命令 | 1 | 1 | 3 |
| 直接关闭消息 | 2 | 1 | 2 |

两次异常退出均与对应进程的 Windows 报告匹配，代码为 `0xc0000409`，子代码 `0xA`。标题栏命令的报告号为 `69054736-425b-48a2-9487-8bad91018969`，直接关闭的报告号为 `07cb1aca-5947-4745-a57c-9e2b78b82a2f`。两种关闭消息均可触发已观察到的故障。两个原始测试组分别位于 `caption-system-command/` 和 `caption-ad55f42c/`。后者中未进入窗口测试的命令行参数错误单独保留，未计入表格。

两组共 10 次原目标散列均一致。增加超时进程记录后，用标题栏命令另跑 3 次，2 次完整通过。第 3 次取消成功且主程序以 0 退出，两秒时限到达时，进程组中唯一仍可识别的进程为 `conhost`（PID 57324）。保留两秒时限和原判定。这条记录定位了本次超时的进程，历史超时进程身份仍未验证。见 `caption-process-evidence/`。

### 2026-11-08 原生对话框崩溃线程取证

测试沿用同一候选和合成文档。观察器只附加到测试脚本创建的 Doc 进程，记录调试事件和线程回溯。两种自建对照分别触发 `__fastfail(10)` 和以 `0xc0000409` 调用 `TerminateProcess`。前者捕获第二次机会异常、参数 `0xA` 和栈，后者只捕获退出事件及退出时上下文。见 [Microsoft 快速失败行为说明](https://learn.microsoft.com/en-us/cpp/intrinsics/fastfail?view=msvc-170)。

- 窗口关闭前连接的 12 次中，5 次完整通过，2 次为主程序正常退出后的子进程超时，5 次在关闭另存窗口时异常退出。5 个 PID 都匹配到 Windows 错误报告中的 `0xc0000409 / 0xA`。该组观察器只记录了这些异常的退出码。
- 改在打开合成文档后连接，并记录全部异常事件。前 5 次完整通过，第 6 次在标题栏系统关闭命令后捕获到故障。故障线程 57320 先报 `0xc0000005` 读取访问异常，再报第二次机会 `0xc0000409`，参数 `0xA`。访问异常的指令地址也出现在快速失败栈中。
- 故障线程的栈包含 `DUI70!DirectUI::ElementProxy::_UsesUIAProxies`、`ElementProxy::DoMethod`、`InvokeHelper::_WndProc` 和 `ElementProvider::DoInvoke`，其下经过 `uiautomationcore`、COM 和原生对话框消息循环，回到 Ely 的 `IModalWindow::Show` 及 [`file_save_dialog`](../../vendor/gpui-pre-windows/src/platform.rs:1595)。模块加偏移形式的帧只用于定位范围。进程退出事件给出了另一线程的栈，单独保留。

18 次原目标散列均一致，候选 Doc 二进制散列与冻结值一致。当前证据将故障定位到原生另存窗口关闭过程中的 DirectUI 无障碍调用。触发请求的客户端、无效状态的来源及修复仍需独立验证。证据在 `.work/window-exit/stack-debug/`，故障原始栈为 `early-6/native-offices-b5413af9/ely-doc/stack.txt`，第一组 Windows 错误匹配为 `windows-errors.json`。

### 2026-11-08 截图与独立系统对话框对照

同一冻结 ElyDoc 候选，交替启用或跳过覆盖确认框的截图，每组 6 次。关闭方式均为 `WM_SYSCOMMAND / SC_CLOSE`。保留确认框定位、拒绝覆盖、等待另存窗口可用、取消回执及目标散列检查。

| 覆盖确认框截图 | 完整通过 | 取消阶段异常退出 | 主程序正常退出后的子进程超时 |
| --- | ---: | ---: | ---: |
| 启用 | 4 | 1 | 1 |
| 跳过 | 3 | 1 | 2 |

两次异常均匹配 Windows 的 `0xc0000409 / 0xA` 记录。12 次原目标散列一致。跳过这张截图仍能复现。

独立 Win32 探针用单独的 STA 线程调用 `IFileSaveDialog::Show`，并用同一套按 PID 限定的测试操作拒绝覆盖和关闭。6 次均收到 `0x800704c7` 取消回执，进程正常退出，合成目标文件散列一致。这是有限的独立对照，仍需核实 Ely 集成或无障碍调用时序中的触发条件。原始报告见 `.work/window-exit/capture-control-1ca46e14/`。

补充组完全跳过所有截图，6 次均通过取消步骤，其中 4 次完整通过，2 次在主程序正常退出后超过子进程时限。此组未复现取消阶段的崩溃。该样本量不足以判断关闭其余截图是否改变触发概率。本轮 Ely 共 18 次目标散列一致，5 次子进程超时各只记录到 `conhost`。测试脚本副本、子进程记录和 Windows 事件匹配都保留在原始报告目录。

### 2026-11-08 关闭时机对照

同一冻结候选，Windows 25H2（26200.9711），使用合成文档。拒绝覆盖确认框消失且另存窗口可见、启用后，交替立即或等待约 1.2 秒发送 `SC_CLOSE`。两组发送前均再次核对窗口属于本次测试进程且启用。计时从初次窗口检查完成算起。

| 关闭命令发送时机 | 完整通过 | 取消阶段异常退出 | 主程序正常退出后的子进程超时 |
| --- | ---: | ---: | ---: |
| 立即（实测 3–9 ms） | 5 | 3 | 0 |
| 延迟（实测 1211–1217 ms） | 4 | 1 | 3 |

延迟组在实测 1211 ms 时仍复现异常。4 次退出均按 PID 匹配到 `0xc0000409 / 0xA`，3 次超时只记录到 `conhost`。16 次原目标文件散列一致。固定等待无法作为可靠规避，数据也不足以比较实际用户操作的发生率。测试脚本、汇总和 Windows 错误记录位于 `.work/window-exit/close-timing-6ce6138c/`。

### 2026-11-08 分离覆盖确认的界面原型

独立 Win32 原型使用合成目标。保留默认选项的对照中，覆盖确认出现时另存窗口仍存在。另一条路径关闭原生 `FOS_OVERWRITEPROMPT`，先读取所选路径并释放文件对话框，再显示带完整目标路径的独立确认。6 次出现独立确认时，原另存窗口均已销毁，默认按钮均为「否」。4 次拒绝、2 次明确同意、1 次直接取消另存均返回预期结果。含默认对照的 8 份合成目标散列一致。原型只返回决定，验证范围是窗口顺序及确认选择。见 [Windows 另存对话框选项](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/ne-shobjidl_core-_fileopendialogoptions)。

正式接入涉及 [Windows 文件对话框](../../vendor/gpui-pre-windows/src/platform.rs:1563)、[Ely 另存流程](../../crates/ely-office/src/save.rs:162)及[实际写入](../../crates/ely-files/src/save.rs:323)。拟先限定 Windows ElyDoc。已有文件须明确确认，绑定所选目标及观察到的版本，在写入提交前再次校验，检测到变化则停止并要求重新选择。目标冲突和原打开文档的冲突分别处理。原本不存在的目标走拒绝覆盖的提交路径，防止文件在选路径后被创建时发生误覆盖。验收覆盖拒绝与取消、明确同意、目标在确认前后变化、另存为新路径和重开。已有目标的最终校验与替换之间仍有并发边界，需单独验证。源码改动按仓库保存相关规则等待确认。

### 2026-11-09 第一步基线与取消状态

在冻结 ElyDoc 候选上先加窗口顺序断言。操作为另存到一份已存在的合成目标，等覆盖确认出现，核对原另存窗口是否已经关闭。旧候选以退出码 `1` 失败，报告 `picker_closed=false` 和 `Expected the Save As picker to close before overwrite confirmation`，目标散列一致。旧版拒绝覆盖后用标题栏关闭的崩溃复现和原始证据见上文。新流程尚无应用集成通过输出。

另用隔离原型输入 `Keep typed name.docx` 并点击取消。输入框读取值正确，`Show` 返回 `800704c7`，随后 `GetFileName` 返回 `S_OK` 但读到的是初始建议名 `guard.docx`。第一步须在取消关闭前捕获目录及输入名，并通过仅 Windows ElyDoc 使用的入口保存这份状态。连同分离确认、重开及回归，预计会超过 80 行，停在生产源码修改之前。

### 2026-11-09 第 1a 步

按拆分后的范围，Windows ElyDoc 的原生文件选择器关闭后才对已有目标显示独立覆盖确认。确认默认选「否」。拒绝、取消和关闭确认框均返回取消。再次另存时使用原建议名。已知限制是重开时不会保留取消前手动输入的文件名或目录，因为取消返回后读到的文件名可能是初始建议名，关闭前捕获状态属于第 1b 步。

第 1a 步保留当前写入流程。目标变更、禁止替换的提交、强制结束进程及其他存储边界按独立写入步骤验收。崩溃复现见上文的标题栏关闭命令对照。新增回归入口为 `windows-native-office-trial.ps1 -Applications doc -SeparatedOverwrite`。

生产差异为 50 行，测试差异另计 63 行。Windows ElyDoc 发布版离线构建退出码为 0。同一版本的测试脚本在冻结旧候选上得到 `picker_closed=false` 和退出码 1。新候选两次均得到 `picker_closed_before_confirmation=true`、`overwrite_default_no=true`、`declined_overwrite_preserves_target=true`、`refusal_leaves_no_temporary_files=true`、`cancel_preserves_target_and_original_suggestion=true`、`cancel_confirmation_preserves_target=true` 和 `approved_overwrite_saved_expected_contents=true`。重开选择器时观察到原建议名 `中文 no-extension`。

两次全流程均在上述检查之后，以 `Owned app left descendant processes` 和退出码 1 结束。主程序两次均以 0 退出，两秒时限时分别只记录到 `conhost`（35120、43784）。按同一问题失败两次即停止的要求，未继续复跑，最终 DOCX/ODT 重开尚无本轮结果。红测、两次候选日志和独立评审差异存于外部测试目录 `ely-doc-1a-9e09f74d/`。

#### 1a 评审补测

- 冻结旧候选只执行一次完整流程对照。旧版保留原生嵌套确认，拒绝后通过原生取消按钮退出。执行到明确同意覆盖时，脚本按独立确认框的按钮 ID 6 查找「是」，旧原生确认框的「是」按钮 ID 为 0，报 `Owned Yes button refused`，未到达进程退出检查。本次单跑无法判定 `conhost`。同一冻结候选在此前的标题栏对照中已有 `conhost` 超时证据（PID 57324，见上文），早于 1a。
- 新候选对预先存在的 DOCX 和 ODT 分别明确同意覆盖，两份目标的散列均改变，独立内容检查通过。联跑的首次 DOCX 重开在内核 worker 启动时失败。分开重开时，DOCX 已打开但打开期间的独立读取遭到共享冲突。最终在不同资料目录和独立进程中打开两份已写文件的字节相同副本，两份均得到 `opened=true`、`content=true`、`sha_unchanged=true` 和进程退出码 `0`。DOCX 在关闭后读取核对。这一检查独立于整组进程的两秒退出门槛。报告位于外部测试目录 `ely-doc-1a-review-dfaa8129/`。
- `App::prompt_for_new_file` 和 `Platform::prompt_for_new_file` 都由 `#[cfg(windows)]` 限定，调用处同样仅 Windows 编译，其他平台仍走 `prompt_for_new_path`。已实测构建 Windows ElyDoc。macOS 和 Linux 仅做源码核对，未编译验证。新增英、中翻译键均放在 `office.risk` 和 `office.state.dirty` 之间。补测使用调整翻译条目顺序前构建的 1a 二进制，键和值相同。

#### 1b 待确认方案

独立确认选「否」后，从已选路径取父目录和文件名，用现有 `SetFolder`、`SetFileName` 创建下一次选择窗口。每轮先释放原生选择器，再显示覆盖确认。仅「否」触发重开，选择器取消或确认框取消直接结束。重开前检查宿主取消状态。若无法取得或设置预填路径，则结束本次另存并沿用现有错误提示，草稿仍可继续编辑。此方案复用已有 COM 调用和消息框，无需捕获输入状态、增加 COM 回调或新增 `unsafe` 操作。预计生产改动 35–55 行，另加拒绝后预填、重新选名、再次取消及确认的回归。超过 80 行先停下。等待确认后才接入。

#### 1b 另存重开

在 Windows ElyDoc 的覆盖框选择「否」后，新选择器使用已选路径的目录和文件名。每次选择均重新检查目标，沿用原选择器的默认扩展名和文件类型过滤。目录失效时弹出提示，随后使用本次另存的默认目录。取消选择器、取消覆盖框或关闭宿主均结束本次流程。文件写入阶段另行验证。

运行 `windows-native-office-trial.ps1 -Applications doc -SeparatedOverwrite -RetryOverwrite`。在 1a 二进制上退出码为 1，阶段为 `reopen-picker-after-no`，输出 `Expected Save As to reopen after No, but the request ended`。选择器已先关闭，覆盖框默认选「否」，目标散列与种子一致。

1a 对照正常打开文档，在重开断言处按预期退出（1）。1b 补测退出码为 0，目录失效时提示并回退到默认目录，确认期间关闭宿主后未重开选择器，原文件及受保护目标散列一致。原始结果见外部证据目录 ely-wqa。

已知未复现问题：此前两次 Windows ElyDoc 1b 测试在文档打开前遇到 LibreOffice worker 异常退出（0xc0000409）。随后在同一工作目录以同一脚本和同一 worker，分别使用全新临时目录及 LibreOffice 配置各运行一次 1a 和 1b，均未复现。原因未确认。保留 E:/ElyOfficeBuild/temp/ely-doc-1b-native 中的两个 LibreOffice 临时目录。

证据位于 `.work/window-exit/`。固定包编译日志为 `build-fixed.stderr.log`，定向测试新旧对照为 `adapter-fixed-retry.log` 和 `adapter-before.log`。12 份语料、3 次 Table 复跑和标准基线分别在 `windows-alpha-d51e8334/`、`windows-alpha-55648afc/`、`windows-alpha-3aea7507/`。Doc 冻结包复跑为 `doc-r38/` 与 `doc-r38-steps/`，修复候选记录为 `doc-candidate/` 与 `doc-cancel-comparison/`。Windows 报告字段分别保存在 `original-windows-errors.json`、`doc-repeat-windows-errors.json` 和 `doc-candidate-windows-errors.json`。
