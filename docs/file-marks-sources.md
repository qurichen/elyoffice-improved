# 文件标记检查：来源与分发

2026-11-16 核对的上游为 [guillaumemeyer/watermarks-remover](https://github.com/guillaumemeyer/watermarks-remover)，固定提交 `5a62be6338d2812372b1da440e55c82922f97d53`；这是本次使用的版本标识，不以会变化的 main 作为分发基线。

| 上游路径 | 采用范围 | Ely 实现与差异 |
| --- | --- | --- |
| `service/scripts/text_unicode.py`（blob `e1b406bdc544407afdf27c3034d5fea44e88b194`） | 核对码点类别和语言/表情上下文需要保护的事实，改写保守规则分类 | `crates/ely-files/src/inspection/classify.rs`；结合 Ely 已有选区检查重新实现 Rust 分类。默认不选；双向符、连接符、变体选择符只读。只清理 TXT 中手动选择的 U+200B/非 BOM U+FEFF，或将指定特殊空格换为 U+0020。 |
| `service/scripts/container_meta.py` | 调查“文本/容器元数据分开检查”的设计 | 未复制容器清理器。FODT 使用现有锁定版本 quick-xml 解析，只读；不移除文档部件，不声称已支持 DOCX/PDF 清理。 |
| `LICENSE`（blob `0a2436a2facf906e40b9807db070eba97630e0cf`） | 保留作者、MIT 授权与免责全文 | `LICENSES/watermarks-remover-MIT.txt`，ElyDoc 打包时携带。 |

以上表格为首版调查记录。本轮扩展如下，替代其中仅TXT/FODT支持范围的历史描述；未复制watermarks-remover的批量容器删除器。其OOXML逻辑会删除整个属性/customXML部件并处理媒体，不满足Ely逐项选择及保留结构的要求；PDF的best-effort路径也不能代替完整重写与旧对象验证。

| 来源及固定版本 | 本轮采用/改写范围 | 许可与证据 |
| --- | --- | --- |
| jwkirchenbauer/lm-watermarking `82922516930c02f8aa322765defdb5863d07a00e`，watermark_processor.py | `marks_kgw.py`适配simple_1种子、CPU randperm绿名单、去重二元组与z统计；不带上游服务或通用检测结论。p值用math.erfc等价计算；无normalizer。 | Apache-2.0；`LICENSES/KGW-Apache-2.0.txt`及NOTICE。对照中直接运行固定参考生成器/检测器；未启用normalizer，导入桩若被调用会失败。 |
| ShieldMnt/invisible-watermark `68d0376d94a4701ed240af0841ec12e00676e325`，imwatermark/maxDct.py | `marks_pixels.py`适配解码，固定Haar/4×4/scales；产品不含像素编码或修改。用上游编码器在公开test_vectors/original.jpg、peppers.png生成已知对照。 | MIT；`LICENSES/invisible-watermark-MIT.txt`。照片只作本机验证，不能据算法代码MIT自动推断照片再分发权。 |
| openai-community/gpt2 `607a30d783dfa663caf39e06633721c8d4cfcd7e` | 产品只需tokenizer.json，SHA256 `8414cab924d8b9b33013f0d221c5862f365ee9be39c5c2bfae8a5a9e970478a6`；参考验证另下载公开GPT-2 safetensors，不随产品运行加载。 | GPT-2 MIT文本在LICENSES；资产URL/散列、样本种子与参数在本轮证据。检测CPU Torch 2.15.0+cpu、tokenizers 0.22.2。 |
| pikepdf 10.18.2 / qpdf | 原生Python选择性Info/XMP节点修改，禁用自动XMP/Info同步，完整非增量重写；重新核对字段、流、页数、EOF/Prev和旧canary。 | pikepdf MPL-2.0、qpdf Apache-2.0；实际wheel附带许可证复制到`LICENSES/file-marks-runtime/pikepdf/`，源码和版本URL在依赖清单。 |
| lxml 6.1.3 | DOCX/ODT内存XML解析与精确节点修改，拒绝DTD/实体，不删除属性部件或更改未触及关系。 | BSD系许可及libxml2/libxslt通知随wheel保留在运行库许可目录。 |
| Pillow 13.0.0、PyWavelets 1.10.0、OpenCV 5.0.0.93、NumPy 2.5.5、olefile 0.47 | 本地图像/ZIP保护、元数据读取及特定像素解码依赖，不复用上游自动擦除服务。 | 实际安装元数据与许可证见`file-marks-runtime-inventory.json`和对应LICENSES子目录。 |
| contentauth/c2pa-python 0.39.0 | SDK读取与验证真实嵌入凭证，显式allowed_network_hosts=[]、remote_manifest_fetch=false、ocsp_fetch=false；不做信任下载。 | Apache-2.0文本保留。公开样本固定c2pa-rs `2b694cbb637cc60c8268438eb32d8a6236f91314`，C.jpg/cloud.jpg/cloudx.jpg；状态不等于作者受信任。 |
| rapidocr-onnxruntime 1.2.3、onnxruntime 1.32.0 | 本地PP-OCRv3文字框与分数，OpenCV轮廓框仅作图形/Logo候选。 | RapidOCR Apache-2.0、ONNX Runtime MIT；三个本地ONNX模型大小与SHA256记入证据，默认不下载。 |

产品Python代码：`scripts/file-marks/`；Rust桥接：`crates/ely-files/src/inspection/{binary,worker,paths,job}.rs`；ElyDoc界面：`apps/ely-doc/src/filemarks/`。所有后端只接收快照字节和显式参数，不接收原文件路径。外部模型连接仍是原有选区翻译/写作模块，与本地检查分开。

运行依赖的实际版本、源码URL与随wheel许可文件位置在`docs/file-marks-runtime-inventory.json`。该清单记录实际安装结果，不替代完整发行包SBOM。测试专用python-docx、odfpy、pypdf、transformers和公开生成模型不属于检查运行时必需组件。

本轮没有把用户文件交给上游网站或真实模型服务。参考代码只在合成/公开对照验证中本地运行。

上游 MIT 允许修改与分发，要求在副本或实质性部分中保留版权及许可。仓库自有改动继续遵循根目录 AGPL-3.0-or-later；不将上游 MIT 文本改写为 AGPL，不把整项目改为 MIT。ElyDoc 分发脚本同时携带根许可、MIT 文本与本来源说明。二进制分发仍需提供本版本对应的完整源码和构建修改；保留现有 LibreOffice 等独立许可义务。本次只核对新增来源，不声称已完成整个发行包的许可审计。

依据：[上游固定版本许可](https://github.com/guillaumemeyer/watermarks-remover/blob/5a62be6338d2812372b1da440e55c82922f97d53/LICENSE)、根 `LICENSE`、`docs/licenses.md`。
