---- MODULE MouseBackPress ----
\* What a press of the mouse's Back button does (0.1.30; nsh 0.10's
\* `on_aux_click`, docs/design/nsh-0.10.md 4.1). `window()`'s handler calls
\* `MouseBack::press` (src/shell/mod.rs):
\*   palette open or Clone dialog up -> nothing;
\*   Settings shown -> `prefs.close()`;
\*   else the shown pane's Back (`repository()`): a dialog up
\*   (`store.prompt`) -> nothing; else Insights, else the file view, else the
\*   diff is closed.
\* Settings has dialogs of its own (Add remote, a remote's Remove;
\* src/shell/settings.rs `prompt_layer(repo.store, ..)`): they are the
\* shown repository's `store.prompt`, drawn over Settings while it is shown
\* and over the repository pane (`prompt_layer(store, .., !prefs.shown)`)
\* once it is not. Settings ▸ Shortcuts records a key (`prefs.recording`),
\* which Escape leaves to the recorder.
\*
\* Promise (the design and `MouseBack::press`'s comment): "nothing with a
\* dialog up: a stray button never dismisses what asks a question", nor
\* ends what Escape would only cancel (DialogStays): a press with a dialog
\* up, or while a shortcut records, changes nothing.
\*
\* Mode: "code" (0.1.30); "guarded" (suggested fix: `press` returns first
\* when the shown repository has a dialog or a shortcut records);
\* "guardedNoRecording" (mutation of the fix: the dialog checked, not the
\* recording); "unguardedPane" (mutation of the code: the pane's Back
\* without its `store.prompt` check, so even the repository's dialog goes
\* unguarded).
EXTENDS Naturals

CONSTANT Mode

VARIABLES
    settings,   \* prefs.shown
    prompt,     \* the shown repository's store.prompt is Some
    recording,  \* prefs.recording (Settings ▸ Shortcuts)
    insights,   \* store.insights().open
    file,       \* store.inspect().open is Some
    diff,       \* store.diff is Some
    palette,    \* palette::is_open
    cloning,    \* ws.cloning
    broke       \* ghost: a press changed something with a dialog up / recording

vars == <<settings, prompt, recording, insights, file, diff, palette, cloning, broke>>
ui == <<settings, prompt, recording, insights, file, diff, palette, cloning>>

\* The pane's Back registered in `repository()` (MouseBack::set's closure).
PaneBack ==
    IF prompt /\ Mode # "unguardedPane" THEN UNCHANGED <<insights, file, diff>>
    ELSE IF insights THEN insights' = FALSE /\ UNCHANGED <<file, diff>>
    ELSE IF file THEN file' = FALSE /\ UNCHANGED <<insights, diff>>   \* file_view::back
    ELSE IF diff THEN diff' = FALSE /\ UNCHANGED <<insights, file>>   \* diff_moves.close
    ELSE UNCHANGED <<insights, file, diff>>

\* window()'s on_aux_click, AuxClickButton::Back -> MouseBack::press.
Press ==
    /\ IF \/ palette \/ cloning
          \/ Mode = "guarded" /\ (prompt \/ recording)
          \/ Mode = "guardedNoRecording" /\ prompt
       THEN
          UNCHANGED <<settings, recording, insights, file, diff>>
       ELSE IF settings THEN
          \* prefs.close(); Settings ▸ Shortcuts' cleanup ends a recording.
          /\ settings' = FALSE /\ recording' = FALSE
          /\ UNCHANGED <<insights, file, diff>>
       ELSE PaneBack /\ UNCHANGED <<settings, recording>>
    /\ broke' = (broke \/ ((prompt \/ recording) /\ <<settings', recording', insights', file', diff'>> # <<settings, recording, insights, file, diff>>))
    /\ UNCHANGED <<prompt, palette, cloning>>

\* The rest of the app, as the user moves about (each a toggle the code
\* allows; a recording only in Settings, a dialog over either).
OpenSettings == ~settings /\ ~prompt /\ settings' = TRUE /\ UNCHANGED <<prompt, recording, insights, file, diff, palette, cloning, broke>>
Ask == ~prompt /\ ~recording /\ prompt' = TRUE /\ UNCHANGED <<settings, recording, insights, file, diff, palette, cloning, broke>>
Answer == prompt /\ prompt' = FALSE /\ UNCHANGED <<settings, recording, insights, file, diff, palette, cloning, broke>>
Record == settings /\ ~prompt /\ recording' = ~recording /\ UNCHANGED <<settings, prompt, insights, file, diff, palette, cloning, broke>>
OpenDiff == ~settings /\ ~prompt /\ diff' = TRUE /\ UNCHANGED <<settings, prompt, recording, insights, file, palette, cloning, broke>>
OpenFile == ~settings /\ ~prompt /\ file' = TRUE /\ UNCHANGED <<settings, prompt, recording, insights, diff, palette, cloning, broke>>
OpenInsights == ~settings /\ ~prompt /\ insights' = TRUE /\ UNCHANGED <<settings, prompt, recording, file, diff, palette, cloning, broke>>
Palette == palette' = ~palette /\ UNCHANGED <<settings, prompt, recording, insights, file, diff, cloning, broke>>
Clone == cloning' = ~cloning /\ UNCHANGED <<settings, prompt, recording, insights, file, diff, palette, broke>>

Init ==
    /\ settings = FALSE /\ prompt = FALSE /\ recording = FALSE
    /\ insights = FALSE /\ file = FALSE /\ diff = FALSE
    /\ palette = FALSE /\ cloning = FALSE /\ broke = FALSE

Next ==
    \/ Press \/ OpenSettings \/ Ask \/ Answer \/ Record
    \/ OpenDiff \/ OpenFile \/ OpenInsights \/ Palette \/ Clone

Spec == Init /\ [][Next]_vars

TypeOK == ui \in BOOLEAN \X BOOLEAN \X BOOLEAN \X BOOLEAN \X BOOLEAN \X BOOLEAN \X BOOLEAN \X BOOLEAN

DialogStays == ~broke
====
