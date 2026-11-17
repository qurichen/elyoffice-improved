import io
import zipfile


def archive(parts):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED) as z:
        for name, value in parts.items():
            z.writestr(name, value.encode() if isinstance(value, str) else value,
                       compress_type=zipfile.ZIP_STORED if name == "mimetype" else zipfile.ZIP_DEFLATED)
    return out.getvalue()


def docx(signed=False):
    parts = {
        "[Content_Types].xml": '''<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="bin" ContentType="application/octet-stream"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/><Override PartName="/docProps/app.xml" ContentType="application/vnd.openxmlformats-officedocument.extended-properties+xml"/><Override PartName="/docProps/custom.xml" ContentType="application/vnd.openxmlformats-officedocument.custom-properties+xml"/></Types>''',
        "_rels/.rels": '''<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="r2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/><Relationship Id="r3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/extended-properties" Target="docProps/app.xml"/><Relationship Id="r4" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/custom-properties" Target="docProps/custom.xml"/></Relationships>''',
        "docProps/core.xml": '''<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:creator>KEEP-AUTHOR</dc:creator><dc:rights>KEEP-COPYRIGHT</dc:rights></cp:coreProperties>''',
        "docProps/app.xml": '''<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties"><Application>KEEP-APP</Application></Properties>''',
        "docProps/custom.xml": '''<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/custom-properties" xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes"><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="2" name="InternalTag"><vt:lpwstr>REMOVE-ME-UNIQUE</vt:lpwstr></property><property fmtid="{D5CDD505-2E9C-101B-9397-08002B2CF9AE}" pid="3" name="Source"><vt:lpwstr>KEEP-SOURCE</vt:lpwstr></property></Properties>''',
        "word/document.xml": '''<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body><w:p><w:r><w:t xml:space="preserve">中​文 KEEP-CITATION 👩‍💻</w:t></w:r><w:hyperlink r:id="link1"><w:r><w:t>KEEP-LINK</w:t></w:r></w:hyperlink><w:ins w:id="1" w:author="KEEP-REVIEWER"><w:r><w:t>KEEP-REVISION</w:t></w:r></w:ins><m:oMath><m:r><m:t>x+y</m:t></m:r></m:oMath></w:p><w:sectPr/></w:body></w:document>''',
        "word/_rels/document.xml.rels": '''<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="link1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink" Target="https://example.invalid/KEEP-LINK" TargetMode="External"/></Relationships>''',
        "word/media/preserved.bin": b"UNSELECTED-MEDIA-BYTES",
    }
    if signed:
        parts["_xmlsignatures/sig1.xml"] = '<Signature xmlns="http://www.w3.org/2000/09/xmldsig#"/>'
    return archive(parts)


def odt(encrypted=False):
    encryption = '<manifest:encryption-data/>' if encrypted else ''
    return archive({
        "mimetype": "application/vnd.oasis.opendocument.text",
        "META-INF/manifest.xml": f'''<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:media-type="application/vnd.oasis.opendocument.text"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml">{encryption}</manifest:file-entry><manifest:file-entry manifest:full-path="meta.xml" manifest:media-type="text/xml"/></manifest:manifest>''',
        "meta.xml": '''<office:document-meta xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/" office:version="1.3"><office:meta><dc:creator>KEEP-AUTHOR</dc:creator><dc:rights>KEEP-COPYRIGHT</dc:rights><meta:user-defined meta:name="InternalTag" meta:value-type="string">REMOVE-ME-UNIQUE</meta:user-defined></office:meta></office:document-meta>''',
        "content.xml": '''<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" office:version="1.3"><office:body><office:text><text:p>中​文 KEEP-CITATION 👩‍💻<text:span>KEEP-SPAN</text:span></text:p></office:text></office:body></office:document-content>''',
        "styles.xml": '''<office:document-styles xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" office:version="1.3"><office:styles/></office:document-styles>''',
        "Pictures/preserved.bin": b"UNSELECTED-MEDIA-BYTES",
    })


def pdf(encrypted=False):
    import pikepdf
    document = pikepdf.new()
    page = document.add_blank_page()
    page.Resources = pikepdf.Dictionary(Font=pikepdf.Dictionary(F1=pikepdf.Dictionary(Type=pikepdf.Name.Font, Subtype=pikepdf.Name.Type1, BaseFont=pikepdf.Name.Helvetica)))
    page.Contents = document.make_stream(b"BT /F1 12 Tf 50 700 Td (KEEP-BODY) Tj ET")
    document.docinfo["/Author"] = "REMOVE-ME-UNIQUE"
    document.docinfo["/Producer"] = "KEEP-PRODUCER"
    xmp = document.make_stream(b'''<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:creator><rdf:Seq><rdf:li>REMOVE-ME-UNIQUE</rdf:li></rdf:Seq></dc:creator><dc:rights>KEEP-COPYRIGHT</dc:rights></rdf:Description></rdf:RDF></x:xmpmeta>''')
    xmp.Type = pikepdf.Name.Metadata
    xmp.Subtype = pikepdf.Name.XML
    document.Root.Metadata = xmp
    out = io.BytesIO()
    document.save(out, fix_metadata_version=False, encryption=pikepdf.Encryption(user="fixture-public-password", owner="fixture-public-owner") if encrypted else None)
    return out.getvalue()
