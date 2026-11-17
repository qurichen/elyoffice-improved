"""Own synthetic fixtures; no private documents or downloaded photographs."""
import io
from pathlib import Path
from fixtures import docx, odt, pdf, archive


def make(output):
    output.mkdir(parents=True, exist_ok=True)
    for fmt, factory in [("docx", docx), ("odt", odt), ("pdf", pdf)]:
        (output / f"minimal.{fmt}").write_bytes(factory())
        (output / f"corrupt.{fmt}").write_bytes(b"NOT-A-VALID-DOCUMENT")
    from PIL import Image, ImageDraw, PngImagePlugin
    picture = Image.new("RGB", (640, 320), "white")
    draw = ImageDraw.Draw(picture)
    draw.rectangle((40, 40, 100, 100), outline="blue", width=5)
    draw.text((130, 70), "ELY SAMPLE - VISIBLE TEXT", fill="black", font_size=26)
    metadata = PngImagePlugin.PngInfo()
    metadata.add_text("Author", "KEEP-IMAGE-AUTHOR")
    image = io.BytesIO(); picture.save(image, format="PNG", pnginfo=metadata)
    (output / "text-and-logo.png").write_bytes(image.getvalue())
    from docx import Document
    from docx.shared import Inches
    from docx.oxml import OxmlElement
    from docx.oxml.ns import qn
    document = Document()
    document.core_properties.author = "KEEP-AUTHOR"
    document.core_properties.title = "SELECTIVE-CLEANUP-COMPLEX"
    document.add_heading("Ely complex document / 中文", 0)
    paragraph = document.add_paragraph("中\u200b文\u00a0KEEP-CITATION 👩‍💻 ")
    paragraph.add_run("KEEP-BOLD").bold = True
    document.add_comment(paragraph.runs[0], "KEEP-COMMENT", author="KEEP-REVIEWER")
    math = OxmlElement("m:oMath"); run = OxmlElement("m:r"); text = OxmlElement("m:t")
    text.text = "x\u200by"; run.append(text); math.append(run); paragraph._p.append(math)
    change = OxmlElement("w:ins"); change.set(qn("w:id"), "1"); change.set(qn("w:author"), "KEEP-REVIEWER")
    run = OxmlElement("w:r"); text = OxmlElement("w:t"); text.text = "KEEP\u200bREVISION"
    run.append(text); change.append(run); paragraph._p.append(change)
    table = document.add_table(rows=2, cols=2)
    table.cell(0, 0).text = "KEEP-TABLE"; table.cell(1, 1).text = "表格"
    document.add_picture(io.BytesIO(image.getvalue()), width=Inches(3))
    document.sections[0].header.paragraphs[0].text = "KEEP-HEADER"
    document.save(output / "complex.docx")
    import zipfile
    with zipfile.ZipFile(io.BytesIO(odt())) as z:
        values = {name: z.read(name) for name in z.namelist()}
    values["Pictures/image.png"] = image.getvalue()
    values["META-INF/manifest.xml"] = values["META-INF/manifest.xml"].replace(b"</manifest:manifest>", b'<manifest:file-entry manifest:full-path="Pictures/image.png" manifest:media-type="image/png"/></manifest:manifest>')
    values["content.xml"] = values["content.xml"].replace(b"<office:body>", b'<office:body>').replace(b"</text:p>", b'<text:a xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="https://example.invalid/source">KEEP-LINK</text:a><office:annotation><text:p>KEEP-COMMENT</text:p></office:annotation></text:p>', 1)
    (output / "minimal-extended.odt").write_bytes(archive(values))
    from odf.opendocument import OpenDocumentText
    from odf.text import P, A
    from odf.meta import UserDefined
    from odf.dc import Creator
    from odf.office import Annotation
    from odf.style import Style, TextProperties, PageLayout, PageLayoutProperties, MasterPage
    document = OpenDocumentText()
    style = Style(name="Body", family="paragraph")
    style.addElement(TextProperties(fontfamily="Liberation Serif", fontsize="12pt"))
    document.styles.addElement(style)
    page = PageLayout(name="Page")
    page.addElement(PageLayoutProperties(pagewidth="21cm", pageheight="29.7cm", margin="2cm"))
    document.automaticstyles.addElement(page)
    document.masterstyles.addElement(MasterPage(name="Standard", pagelayoutname=page))
    paragraph = P(stylename=style, text="中\u200b文\u00a0KEEP-CITATION 👩‍💻")
    paragraph.addElement(A(href="https://example.invalid/source", text="KEEP-LINK"))
    annotation = Annotation(); annotation.addElement(P(text="KEEP-COMMENT")); paragraph.addElement(annotation)
    document.text.addElement(paragraph)
    document.meta.addElement(Creator(text="KEEP-AUTHOR"))
    document.meta.addElement(UserDefined(name="InternalTag", valuetype="string", text="REMOVE-ME-UNIQUE"))
    from odf.draw import Frame, Image as OdfImage
    image_path = document.addPictureFromString(image.getvalue(), mediatype="image/png")
    frame = Frame(width="10cm", height="5cm", anchortype="paragraph")
    frame.addElement(OdfImage(href=image_path))
    image_paragraph = P(); image_paragraph.addElement(frame); document.text.addElement(image_paragraph)
    document.save(str(output / "complex.odt"), addsuffix=False)
    import pikepdf
    document = pikepdf.open(io.BytesIO(pdf()))
    document.add_blank_page()
    document.attachments["source.txt"] = b"KEEP-ATTACHMENT-SOURCE"
    document.pages[0].Annots = pikepdf.Array([document.make_indirect(pikepdf.Dictionary(
        Type=pikepdf.Name.Annot, Subtype=pikepdf.Name.Text, Rect=pikepdf.Array([10, 10, 20, 20]), Contents="KEEP-COMMENT"))])
    document.save(output / "complex.pdf", fix_metadata_version=False)
    (output / "signed.docx").write_bytes(docx(signed=True))
    (output / "encrypted.odt").write_bytes(odt(encrypted=True))
    (output / "encrypted.pdf").write_bytes(pdf(encrypted=True))


if __name__ == "__main__":
    import sys
    make(Path(sys.argv[1]))
