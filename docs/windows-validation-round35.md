# Metadata dates and operation feedback (LOCAL.R35)

The user reported no visible response after applying/saving a creation date.
The previous UI required a full UTC timestamp while DOCX could expose existing
values without Z, and result/error text was below all fields in the scrolling
form. The new editor accepts YYYY-MM-DD, YYYY-MM-DD HH:MM:SS, and ISO UTC
whole-second timestamps. Edited values explicitly use UTC; unchanged raw
properties remain untouched. Document metadata and Windows file times are
explained separately.

Validation and completion text now stays below the inner scrolling form.
An Apply and save file button applies checked properties before invoking the
normal save/Save As flow. Applying alone retains unsaved changes. Invalid,
pending, applied, no-change and invalidated-panel states are distinct.

Shared Doc/Table/Show save feedback occurs after a successful disk write;
subsequent edits are still described as unsaved. Kernel command batches and
clipboard actions report their actual result once. Known editing shortcuts use
checked command dispatch. Raw unsupported shortcuts do not claim success.
Automatic search recounts are quiet; explicit find/replace commands that only
confirm processing use informational feedback rather than claiming a change.
Copy success is independent of an HTML marker; empty paste/copy and empty undo
history are distinguished from a successful action. Ordinary typing, scrolling
and internal repaint work do not emit completion toasts. Existing export, AI,
translation and transcription feedback remains in its own workflow.

Accepted build: `E:/ElyOfficeBuild/qa-round35/rust-attempt3`. Tests, release and
check all exit 0. All 18 scoped source paths match the E build mirror. No worker
IPC or C++ engine change was required; the R34 engine and R33 worker are reused.
The Doc release SHA-256 is
`2019C3D74D0ACE750DD49FF24DE5DA15E9ED1D687E0882C8D23E3125ED1241C7`.

- Complete Doc regression: 124 passed; no skipped tests or forced cleanup.
- Core feedback regressions: 4 passed, including real checked-shortcut/empty
  history behavior and clipboard-result classification.
- i18n: 5 passed. Table XLSX save/reopen: 1 passed. Show PPTX save/reopen: 1 passed.
  These are 135 unique passing tests; targeted metadata/feedback reruns overlap
  the complete Doc suite and are not counted twice.
- Targeted metadata: 9 passed. The GPUI event/layout tests click the rendered
  buttons, verify visible invalid-date feedback, and save/reopen creation dates
  in actual DOCX and ODT files through a real LOK worker. Cancellation and a
  changed document do not produce false success or start an unintended save.
- Targeted feedback: 4 passed, proving delayed save acknowledgement, cancellation,
  stale-command rejection, one batch notice and quiet automatic search recounts.
- Existing regression assertions remain unchanged; only the new test-module
  declaration and required notification field were added to old test files.

The GPUI tests use the test window platform. They are not a manual/native-window
metadata editing walkthrough. The portable smoke checks independently cover
native open/render/close for all three applications with the bundled engine,
unchanged synthetic inputs, empty child jobs and exit 0.

The 6,168 historical protected artifacts and Git index were verified unchanged.
Earlier failed build/test attempts are retained. The old R34 drag diagnostic
DV_E_FORMATETC and older input incidents remain OPEN with their original
attribution limits; this round does not claim to resolve them.

Independent R1 review: PASS (`tasks/reviews/local-round35-metadata-feedback-r1.md`). Desktop shortcuts were verified pointing to `E:/ElyOffice-Improved-R35` after
the integrity gate passed. Original shortcuts and older versions remain intact.
The existing R34 Doc window was left running: save and exit the older process
before launching the updated desktop shortcut.
