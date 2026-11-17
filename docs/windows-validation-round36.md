# Spelling hints, selection actions and variable transcription (LOCAL.R36)

ElyDoc exposes the existing local spelling engine through explicit Review menu
commands and a status-bar state. `spell.online` uses LibreOffice's actual
`Enable` boolean argument and waits for the reported SpellOnline state. Toggling
the hint does not mark a document edited. Existing spelling suggestions remain
in the error word's context menu. The portable bundle includes English
dictionaries; this work does not implement Chinese typo or grammar detection.

The text context menu offers Translate selected text and Transcribe selected
text. Its original tab and paired mouse-down/release read are retained. A
changed selection or tab is refused. Translation opens a preview and retains
the existing opt-in connection and explicit send action. Transcription prefills
plain text, binds its original document revision and selection, and replaces
that selection only after Start. No global keyboard injection is involved.

Transcription offers fixed speed or an explicit minimum/maximum range of
1–3000 complete characters per minute. A 40-character cycle rises to the
maximum over 20 characters and returns over 20. Apply speed works while waiting,
in flight or paused; it replaces the pending timer generation or uses the new
pace after the current acknowledged character. Real speed includes engine
processing time. Invalid bounds preserve the applied pace and show an error.
Pause/resume, stop and invalidation retain only acknowledged progress. A final
in-flight callback cannot overwrite a stopped/invalidated notice with success.

The C++ engine is unchanged; the new command mapping requires a matched R36
Rust worker. Release programs and that worker were built in
`E:/ElyOfficeBuild/qa-round36/rust-attempt4` (worker, tests, release and clippy
all exit 0). Final tests and clippy were rebuilt in `rust-final`. Only three
independent cfg(test) files changed after release4: view synchronization in two
translation fixtures, and the new tab-switch safety test. Product sources are
identical. `test-only-changes.json` and each program's `reused_from` record
document this reuse; all 24 scoped source paths match the E build mirror.

The Doc release SHA-256 is
`676FC1E010B9704C37E35F8A83DCA8F3FF3152F5A48540E787490E3368B10F04`.
The paired worker is
`66E880381859AFDA1EEAE6DC8A2240446883E01753434C51EBC69C616259E76F`.

- Complete final Doc regression: 135 passed, no skips or forced cleanup;
  `doc-final`, 317.49 seconds of tests.
- Shared feedback: 4 passed. Pointer pairing guards: 2 passed. Table selection
  and filter context guards: 8 passed. English/Chinese i18n: 5 passed. Table XLSX
  and Show PPTX save/reopen: 1 each. These and Doc are 156 unique passing tests.
- The actual error-underline pixels change on/off; enabling/disabling twice
  reports actual state and leaves a clean document clean.
- GPUI event tests with the real worker click the text context menu and
  transcription buttons. They verify selected-only translation, selected-text
  prefill/replacement, Unicode, invalid speed ranges, live and paused speed
  updates, stale timers, stop/close/tab/caret guards, and visible validation.
  Existing translation assertions are unchanged; two fixtures now wait for
  view updates after directly modifying their worker selection.
- Three native portable smoke checks open, render and close Doc/Table/Show
  using the bundled engine and worker, exit 0, leave no owned process behind,
  and preserve the source files. These smoke checks do not claim a manual
  native spelling or transcription walkthrough.
- `E:/ElyOffice-Improved-R36` contains 4906 manifest-listed files, 629.4 MiB.
  Independent R1 review passed in
  `tasks/reviews/local-round36-selection-spelling-r1.md`.

The three existing shortcuts in `Desktop/Ely Office 改进版` now target the
R36 Doc/Table/Show executables, with their old shortcuts backed up in
`.work/round36/desktop-before`. The new R36 usage note was copied alongside
them. Existing program folders remain available. No user application was
closed or restarted; save and fully exit the old application before opening
the updated desktop shortcut. Desktop records are in
`.work/round36/shortcuts.json`.

The early compile/test attempts remain in qa-round36. Early interaction tests
found untracked right-button releases and a speed button inside the scroll
area; both were fixed before the final build. New fixture failures around
asynchronous tab switching and reading empty selection text were corrected
without weakening existing regression assertions. Earlier failures have not
been relabelled as passing. All 6507 protected historical artifacts, Git HEAD,
index and its 120 staged files remain unchanged. R34's native drag diagnostic
and older unresolved input-attribution limits remain open.
