# Spelling controls and Aptos availability (LOCAL.R37)

The affected installation was R36. Aptos existed in the Office cloud font
cache without a Windows font registration. The official Microsoft Aptos
download supplied 28 TrueType files. Each file passed its SFNT checksum and
name-table check. All 28 were installed for the current Windows user, and
Windows enumerated the nine expected family names. The portable package keeps
the font resources from R36. [Microsoft Aptos Fonts](https://www.microsoft.com/en-us/download/details.aspx?id=106087)

The old engine drew English spelling underlines on Chinese text with an
English language tag. A separate R36 window reproduced it. The old status
label was passive and could be absent before the first state callback. A
physical click on Review → Disable spelling hints did work in the controlled
window and cleared the underlines. The preceding UI Automation menu lookup
failed to enumerate a row. Its result is preserved separately from the
successful coordinate click.

Patch 0076 divides Asian and Latin fragments for English locales before
Hunspell checks the word. Pure Asian text is skipped. Latin fragments keep
the existing English spelling checks. The document language and content
are preserved. The status bar always offers a way to turn spelling hints
off while a document is open. Once an engine state arrives, the button shows
the actual state and toggles it.

The engine was rebuilt in `qa-round37/engine-build2`. The first build stopped
at a missing ICU include path. The accepted patch includes the same
`icu_headers` declaration used by other LibreOffice libraries. The previous
engine output in the build tree was restored byte for byte. The accepted
merged library is archived separately. Both patched source files were
normalized to LF after the build, and the reverse patch check passes.

The final runtime candidate is `E:/ElyOffice-Improved-R37`. The Doc frontend
was built in `rust-attempt3`. The archived R36 Table and Show frontends and
worker are reused with the updated engine. The release executable hashes
are identical in `rust-final`. Only the two new spelling test modules
changed when the pixel assertions were calibrated to the unmarked rendering.
The initial failed tests remain in `spelling-targeted` and `doc-final`.

The native `native-final` window accepted three clicks on the status button
and then Review menu enable and disable clicks. The Chinese line's pixel
count matched the unmarked reference while spelling hints were on. The
English typo added 125 red pixels, and each off route restored the same
unmarked rendering. The sample file bytes matched at exit. The three
portable applications also passed open, render and close checks using the
bundled engine and worker. The fresh worker found Aptos in its font list
and continued to report the deliberately missing family.

The calibrated test executable reproduced the old engine's Chinese
underline failure. Its two pixel counts were 543 with spelling on and
171 with spelling off. The same executable and worker ran `doc-final2`
against the bundled R37 engine. All 139 Doc tests passed in 346.44 seconds.
Another 21 shared, localization, Table and Show tests passed. All 160
accepted runs completed without skips or forced cleanup. The independent
review covered the source, older evidence and font registration. The
implementing agent verified the final runtime. See
`tasks/reviews/local-round37-spelling-fonts-r1.md`.

All three existing desktop shortcuts now point to R37. Their previous
links are backed up in `.work/round37/desktop-before`. The R37 usage note
sits beside the shortcuts. Save your document and fully exit the old
application before launching R37. The existing user window was left open.
