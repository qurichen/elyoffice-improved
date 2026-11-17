# Windows document drops and fonts (LOCAL.R34)

ElyDoc now opens supported documents dropped into its window in new tabs.
Existing unsaved drafts remain intact; repeated files reuse their tab. Multiple
files, Unicode paths, canceled drags, unsupported paths and active dialogs are
covered. Other applications retain their existing drag behavior.

The Windows Tools menu and missing-font banner provide **Add / manage fonts**.
The action opens Windows font settings on a background thread, then reports the
result on the UI thread. Save documents and restart Ely after installing fonts.
The installer remains Windows' own interface; this change does not redistribute
or replace system fonts.

Arial files already exist in `C:/Windows/Fonts`. Patch 0075 fixes an LOK filter
that treated every explicit font style as missing, including Arial/Regular
resolved to the same family and style. Missing families and unavailable styles
still produce warnings. The patch reverse-check matches the compiled source.

Validation used isolated E-drive builds, profiles, test documents and windows.
The final release is `qa-round34/rust-attempt5/accepted-bin/ely-doc.exe`, SHA-256
`0229A1B8C4BA746CC9AB95C6FCCED2B9E2EA79495645BBC7A106C3722EC9ED49`.
The rebuilt merged engine is
`47048993496605F1CB70DE6256CA366E1C11D9F140B5682AD8E5C560E3AD69B0`.

- Final Doc regression: 115 passed, none skipped, exit 0, no forced cleanup
  (`qa-round34/doc-final2`); i18n 5 and platform-app tests 3 passed: 123 total.
- The same earlier test binary fails specifically on Arial/Regular with the
  old engine and passes both font tests with the new engine. The final suite
  includes both tests again. A deliberately missing font remains visible.
- Final Windows Shell IDataObject OLE drop: COPY effect, three document tabs,
  Unicode filename, duplicate file deduplicated, and visible font-manager link.
  The link launches Windows Settings; the app exits 0 with no descendants.
- Post-close SHA-256 checks confirm all three synthetic original files remain
  byte-identical. The bounded functional record is
  `.work/round34/native-functional.json`, linked to raw native-final11 results.
- The initial synchronous Settings call produced a reproducible UI reentrancy
  panic during the font action. Moving it to the background removed that path
  in subsequent native trials. Earlier failed trials remain preserved.

A native diagnostic remains **OPEN**: final11 records one DV_E_FORMATETC ERROR
while dragging, before the files finish opening. It is also recorded before the
asynchronous font fix with the old engine and the R34 drop handler. Its cause
has not been established. Raw native-final11 `completed` remains false because
its strict harness rejects any ERROR. The separate functional record does not
claim an error-free native run or resolve that diagnostic. No log is suppressed.
Historical R28/R29 input incidents retain their separate attribution limits.

`E:/ElyOffice-Improved-R34` contains the R34 Doc frontend and engine, the R33
worker, and the verified R30 Table/Show frontends. Portable package smoke and
independent review evidence are recorded alongside the final delivery manifest.
Desktop shortcuts were verified pointing to R34 after the checks passed.
The R33 directory and original shortcuts are retained for rollback. The user’s
existing R33 Doc process was left running; save and exit it before launching
the updated desktop shortcut.

Independent R1 verdict: bounded source/functional PASS (`tasks/reviews/local-round34-drop-fonts-r1.md`), with the native diagnostic remaining OPEN. The 5,167 historical protected artifacts were
checked unchanged; the Git HEAD, index and existing staged entries are retained.
