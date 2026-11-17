pub(super) const EN: &[(&str, &str)] = &[
    (
        "marks.meta_engine_basis",
        "Metadata · document property {field}. Basis: engine property API. May expose author, editing history or origin; inspection only.",
    ),
    (
        "marks.meta_format_basis",
        "Metadata · file header/format ({field}). Basis: verified UTF-8 bytes or TXT format definition. Affects interpretation, not authorship; read-only.",
    ),
    (
        "marks.meta_fs_basis",
        "Metadata · filesystem property {field}. Basis: OS metadata result. May reveal times, size or permissions; read-only.",
    ),
    (
        "marks.meta_xml_basis",
        "Metadata · office:meta/{field}. Basis: resolved Dublin Core/ODF namespace and decoded XML text. May expose author, rights or origin; read-only.",
    ),
    (
        "marks.unsupported",
        "Inspect UTF-8 TXT, FODT, DOCX, ODT, PDF, PNG, JPEG and WebP. Selective cleanup: TXT, DOCX, ODT and PDF metadata. Other formats are unsupported.",
    ),
    (
        "marks.after",
        "After: {count} selected changes (preview limited to 8192 Unicode characters).",
    ),
    (
        "marks.basis",
        "Basis: exact code point {code} matches the documented Unicode rule list. This is not evidence of AI authorship.",
    ),
    (
        "marks.before",
        "Before (first 8192 Unicode characters; display markers do not change the file):",
    ),
    ("marks.bidi", "Bidirectional control"),
    (
        "marks.bidi_effect",
        "May change reading order; legitimate in RTL text. Read-only in this release.",
    ),
    (
        "marks.cancelled",
        "Cancelled. No new file was requested or publication was stopped before the move.",
    ),
    (
        "marks.changed",
        "The source changed after inspection. Inspect it again before exporting.",
    ),
    ("marks.current", "Inspect Current Document Marks…"),
    (
        "marks.disclosure",
        "For files you own or are authorised to process. Local, read-only inspection; select individual changes, preview, then create a new file. No author, copyright, citation or source information is removed automatically.",
    ),
    ("marks.empty", "Select at least one supported change first."),
    (
        "marks.encoding",
        "Only valid UTF-8 without NUL bytes is supported. UTF-16, legacy encodings and binary data are not converted.",
    ),
    (
        "marks.exists",
        "The destination already exists. Nothing was overwritten; choose a new filename.",
    ),
    ("marks.export", "Confirm and Save New Copy…"),
    (
        "marks.fodt_readonly",
        "FODT XML text and supported direct dc/meta fields are inspected only. Safe FODT rewriting is not implemented.",
    ),
    (
        "marks.fodt_scope",
        "FODT: decoded XML text/CDATA/references, plus simple direct Dublin Core and ODF meta fields in office:meta. Attributes, comments, processing instructions and nested/custom properties are not exhaustively inspected; no cleanup.",
    ),
    ("marks.hidden", "Hidden / formatting character"),
    (
        "marks.hidden_effect",
        "May affect shaping, line breaks or emoji. Such characters also occur in ordinary writing.",
    ),
    (
        "marks.invalid_selection",
        "The chosen change is not supported or was selected more than once. Inspect and select again.",
    ),
    ("marks.io", "File operation failed: {error}"),
    (
        "marks.limit",
        "Inspection stopped at a safety limit: TXT/FODT 1 MiB; binary input 32 MiB; ZIP expanded 128 MiB; XML part 16 MiB; 4096 findings; XML depth 64. No partial-clean success.",
    ),
    (
        "marks.meta.created",
        "Filesystem creation time (UTC Unix seconds; not document author metadata)",
    ),
    ("marks.meta.embedded", "Embedded properties"),
    ("marks.meta.encoding", "Encoding"),
    (
        "marks.meta.modified",
        "Filesystem modification time (UTC Unix seconds)",
    ),
    (
        "marks.meta.none",
        "TXT has no standard embedded author/title/property container. No embedded properties were parsed.",
    ),
    ("marks.meta.readonly", "Filesystem read-only flag"),
    ("marks.meta.size", "File size (bytes)"),
    (
        "marks.metadata",
        "Metadata: unselected fields stay intact. Only enabled, explicitly selected document properties can be removed from a new copy. Filesystem and engine-only properties are read-only.",
    ),
    ("marks.next", "Next"),
    (
        "marks.original",
        "The destination is the original file. Choose a different, unused filename.",
    ),
    (
        "marks.page",
        "Page {page}/{pages} · up to 50 findings per page",
    ),
    (
        "marks.position",
        "byte {byte} (zero-based), line {line}, column {column} (Unicode, one-based)",
    ),
    ("marks.preview", "Preview Selected Changes"),
    ("marks.previous", "Previous"),
    (
        "marks.protected",
        "A read-only, signature or protection marker was found. No cleanup is permitted. Marker presence does not authenticate a signature.",
    ),
    (
        "marks.readonly",
        "Inspection only; this item cannot be changed.",
    ),
    (
        "marks.remove",
        "If selected: remove this occurrence only; line breaks may change.",
    ),
    (
        "marks.replace_space",
        "If selected: replace this occurrence with U+0020; spacing and wrapping may change.",
    ),
    (
        "marks.saved",
        "New copy saved and reopened for byte/content verification. Original file and document session unchanged.",
    ),
    (
        "marks.saving",
        "Saving a new copy. An existing target is refused even if the file picker offers overwrite.",
    ),
    (
        "marks.selection_only",
        "Current document: selected text and engine-exposed properties only, not the complete file package. No cleanup or format conversion; signed/protected content has not been certified safe to rewrite.",
    ),
    ("marks.space", "Special space (may be intentional)"),
    (
        "marks.space_effect",
        "May control width or prevent line breaks. Normal in some languages and layouts.",
    ),
    (
        "marks.stats",
        "Observed characters: {count}/{total} ({percent}%). Percentage describes only the stated text scope, not AI origin or detector evasion.",
    ),
    (
        "marks.structured",
        "This .txt appears to contain structured markup. It will not be cleaned as plain text.",
    ),
    ("marks.title", "Inspect File Marks…"),
    (
        "marks.txt_scope",
        "UTF-8 TXT: all text up to the stated limits. Preserve BOM, CR/LF, unselected bytes and explicit source labels. Only selected U+200B/U+FEFF are removed; selected special spaces become U+0020. New copies only; no metadata editing.",
    ),
    ("marks.unavailable", "Not provided by this filesystem"),
    (
        "marks.unverified",
        "Hidden characters, metadata, statistical schemes and pixel schemes are separate checks. Scheme-specific results require matching keys and parameters; they do not determine general AI authorship.",
    ),
    (
        "marks.verify",
        "Copy verification failed. The original was not modified; inspect the destination before using it.",
    ),
    (
        "marks.xml",
        "Unsupported or damaged XML, DTD/entity declaration, unbound namespace or excessive structure. No XML rewrite is attempted.",
    ),
    (
        "marks.xml_position",
        "file byte {byte} (zero-based), XML text fragment {node}, local line {line}, Unicode column {column}; not a rendered page position",
    ),
];

pub(super) const ZH_CN: &[(&str, &str)] = &[
    (
        "marks.meta_engine_basis",
        "元数据·文档属性{field}。依据：引擎属性接口返回；可能包含作者、编辑历史或来源，本检查只读。",
    ),
    (
        "marks.meta_format_basis",
        "元数据·文件头/格式（{field}）。依据：验证后的UTF-8字节或TXT格式定义；影响内容解释，不用于推断作者，只读。",
    ),
    (
        "marks.meta_fs_basis",
        "元数据·文件系统属性{field}。依据：操作系统metadata返回；可能透露时间、大小或权限，只读。",
    ),
    (
        "marks.meta_xml_basis",
        "元数据·office:meta/{field}。依据：解析到的Dublin Core/ODF命名空间和XML文本；可能包含作者、版权或来源，只读。",
    ),
    (
        "marks.unsupported",
        "支持检查UTF-8 TXT、FODT、DOCX、ODT、PDF、PNG、JPEG、WebP；支持TXT、DOCX、ODT及PDF元数据的选择性清理。其他格式不支持。",
    ),
    (
        "marks.after",
        "修改后：已选{count}项（预览最多8192个Unicode字符）。",
    ),
    (
        "marks.basis",
        "依据：实际码点{code}命中已记录的Unicode规则清单，不能据此判断AI作者。",
    ),
    (
        "marks.before",
        "修改前（前8192个Unicode字符；显示标记不会写入文件）：",
    ),
    ("marks.bidi", "双向控制字符"),
    (
        "marks.bidi_effect",
        "可能改变阅读顺序；从右至左文字也会正常使用。本版只读。",
    ),
    (
        "marks.cancelled",
        "已取消：未选择新文件，或已在移动前停止发布。",
    ),
    (
        "marks.changed",
        "源文件在检查后发生变化，请重新检查后再导出。",
    ),
    ("marks.current", "检查当前文档标记…"),
    (
        "marks.disclosure",
        "仅处理你拥有或获授权的文件。本地只读检查，逐项选择、预览后创建新文件。不自动删除作者、版权、引用或来源信息。",
    ),
    ("marks.empty", "请先选择至少一项支持的改动。"),
    (
        "marks.encoding",
        "仅支持不含NUL的有效UTF-8；不转换UTF-16、旧编码或二进制内容。",
    ),
    (
        "marks.exists",
        "目标文件已存在，未覆盖任何内容，请选择新文件名。",
    ),
    ("marks.export", "确认并另存新副本…"),
    (
        "marks.fodt_readonly",
        "FODT仅检查XML文字与可解析的dc/meta直接属性，尚未实现安全回写。",
    ),
    (
        "marks.fodt_scope",
        "FODT：解码XML文本、CDATA及字符引用；解析office:meta内简单的Dublin Core和ODF meta直接字段。未完整检查属性、注释、处理指令及嵌套/自定义属性；不清理。",
    ),
    ("marks.hidden", "隐藏或格式字符"),
    (
        "marks.hidden_effect",
        "可能影响字形、换行或表情，正常文字中也可能出现。",
    ),
    (
        "marks.invalid_selection",
        "选择包含不支持或重复的改动，请重新检查并选择。",
    ),
    ("marks.io", "文件操作失败：{error}"),
    (
        "marks.limit",
        "检查触及安全上限：TXT/FODT 1 MiB；二进制输入32 MiB；ZIP解压128 MiB；XML部件16 MiB；4096项；XML深度64。不将部分检查报为成功。",
    ),
    (
        "marks.meta.created",
        "文件系统创建时间（UTC Unix秒数，不是文档作者属性）",
    ),
    ("marks.meta.embedded", "内嵌属性"),
    ("marks.meta.encoding", "编码"),
    ("marks.meta.modified", "文件系统修改时间（UTC Unix秒数）"),
    (
        "marks.meta.none",
        "TXT没有标准的内嵌作者、标题或属性容器；没有解析到此类内嵌属性。",
    ),
    ("marks.meta.readonly", "文件系统只读标志"),
    ("marks.meta.size", "文件大小（字节）"),
    (
        "marks.metadata",
        "元数据：保留所有未选字段，仅允许从新副本中删除明确勾选且可修改的文档属性。文件系统属性和仅由引擎提供的属性只读。",
    ),
    ("marks.next", "下一页"),
    ("marks.original", "目标是原文件，请改用其他未使用的文件名。"),
    ("marks.page", "第{page}/{pages}页，每页最多50项"),
    (
        "marks.position",
        "字节偏移{byte}（从0开始），第{line}行、第{column}个Unicode字符（从1开始）",
    ),
    ("marks.preview", "预览所选改动"),
    ("marks.previous", "上一页"),
    (
        "marks.protected",
        "发现只读、签名或保护标记，停止清理。发现标记不代表已验证签名真实性。",
    ),
    ("marks.readonly", "仅检查，此项不能修改。"),
    ("marks.remove", "勾选后仅删除这一处，可能改变换行。"),
    (
        "marks.replace_space",
        "勾选后仅将这一处替换为U+0020，可能改变间距与换行。",
    ),
    (
        "marks.saved",
        "新副本已保存，并重新打开核对字节与内容。原文件和当前文档会话未修改。",
    ),
    (
        "marks.saving",
        "正在保存新副本。即使文件选择器提供覆盖确认，实际写入也会拒绝已有目标。",
    ),
    (
        "marks.selection_only",
        "当前文档：仅检查选中文字与引擎实际提供的属性，不代表完整文件包审查。不清理、不转换；尚未确认签名或受保护内容可安全回写。",
    ),
    ("marks.space", "特殊空格（可能是正常排版）"),
    (
        "marks.space_effect",
        "可能控制宽度或禁止换行，部分语言和排版会正常使用。",
    ),
    (
        "marks.stats",
        "在上述范围内命中{count}/{total}个码点，占{percent}%。这只是字符计数，不是AI来源概率或规避检测成功率。",
    ),
    (
        "marks.structured",
        "这个.txt疑似包含结构化标记，不按纯文本进行清理。",
    ),
    ("marks.title", "文件标记检查…"),
    (
        "marks.txt_scope",
        "UTF-8 TXT：在限额内检查全部文字。保留BOM、CR/LF、未选择字节和显式来源标签；只删除勾选的U+200B/U+FEFF，勾选的特殊空格替换为U+0020。只创建新副本，不编辑元数据。",
    ),
    ("marks.unavailable", "此文件系统未提供"),
    (
        "marks.unverified",
        "隐藏字符、元数据、统计性方案与像素方案分别检查。特定方案需要匹配的密钥与参数；结果不用于通用AI作者判断。",
    ),
    (
        "marks.verify",
        "副本核对失败。原文件未修改，请先检查目标文件再使用。",
    ),
    (
        "marks.xml",
        "XML不受支持或损坏，包含DTD/实体声明、未绑定命名空间或结构超限，不尝试回写。",
    ),
    (
        "marks.xml_position",
        "文件字节偏移{byte}（从0开始），XML文本片段{node}内第{line}行、第{column}个Unicode字符，不是排版页码",
    ),
];
