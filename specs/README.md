# Models

TLA+ models of githago's concurrent and stateful logic, checked with
[everystate](https://github.com/mattzcarey/everystate), a TLC-compatible
model checker (no Java). The rigor reviewer (`.claude/agents/rigor-reviewer.md`)
writes and runs these; anyone changing the modelled code reruns them.
`scripts/specs.sh` runs every `everystate` line below and checks each exit
against the one its comment names (`must exit 12`, `must exit 13`; none named: 0;
any other mention of an exit, such as `exits 12` in passing, is not read), so
keep that wording in the comment of a line you add. CI runs it on every push.

```sh
brew install mattzcarey/tap/everystate   # or: npm i -g everystate, cargo install everystate
cd specs && everystate StoreRefresh.tla  # each Foo.tla reads Foo.cfg next to it
everystate -config StoreRefreshUnguarded.cfg StoreRefresh.tla   # the mutation: must exit 12
everystate StoreRefreshCancel.tla
everystate -config StoreRefreshCancelAsWritten.cfg StoreRefreshCancel.tla   # mutation: must exit 12
everystate -config StoreRefreshCancelStuck.cfg StoreRefreshCancel.tla       # mutation: must exit 13
everystate StoreRefreshError.tla
everystate -config StoreRefreshErrorUnguarded.cfg StoreRefreshError.tla     # mutation: must exit 12
everystate -config StoreRefreshErrorDismissStale.cfg StoreRefreshError.tla  # mutation: must exit 12
everystate BusyGlyph.tla
everystate -config BusyGlyphReduced.cfg BusyGlyph.tla
everystate -config BusyGlyphUnchecked.cfg BusyGlyph.tla                     # mutation: must exit 12
everystate PromptClose.tla                                                  # a suggested fix
everystate -config PromptCloseAsWritten.cfg PromptClose.tla                 # the code: must exit 12 (open finding)
everystate -config PromptCloseAsWrittenTwice.cfg PromptClose.tla            # the code: must exit 12 (open finding)
everystate DiffClose.tla                                                    # a suggested fix
everystate -config DiffCloseAsWritten.cfg DiffClose.tla                     # the code: must exit 12 (open finding)
everystate -config DiffCloseAsWrittenFaded.cfg DiffClose.tla                # the code: must exit 12 (open finding)
everystate PromptDismiss.tla                                                # the code (after the dialog fix)
everystate -config PromptDismissNoGuard.cfg PromptDismiss.tla               # mutation: must exit 12
everystate -config PromptDismissClearAlways.cfg PromptDismiss.tla           # mutation: must exit 12
everystate DiffReopen.tla                                                   # the code (after the diff fix)
everystate -config DiffReopenNoReplay.cfg DiffReopen.tla                    # mutation: must exit 12
everystate -config DiffReopenNoBumpSame.cfg DiffReopen.tla                  # mutation: must exit 12
everystate -config DiffReopenNoFinish.cfg DiffReopen.tla                    # mutation: must exit 12
everystate CommitLanding.tla                                                # the code (landing holds the id the Commit made)
everystate PromptInert.tla                                                  # the code (nsh effects in the same turn)
everystate -config PromptInertLate.cfg PromptInert.tla                      # the code before (inert = store empty), effects late: must exit 12
everystate -config PromptInertMine.cfg PromptInert.tla                      # the code (inert = not mine), effects late: passes
everystate -config PromptInertNever.cfg PromptInert.tla                     # mutation (never inert, the code before): must exit 12
everystate -config CommitLandingAsWritten.cfg CommitLanding.tla             # the code before: must exit 12
everystate UndoRun.tla                                                      # the code (busy gate + undo record)
everystate -config UndoRunUngated.cfg UndoRun.tla                           # mutation (no busy check): must exit 12
everystate -config UndoRunUnchecked.cfg UndoRun.tla                         # mutation (undo without the HEAD check): must exit 12
everystate SelectionById.tla                                                # the code (selection keyed by commit id)
everystate -config SelectionByIdIndex.cfg SelectionById.tla                 # the code before (a row index): must exit 12
everystate -config SelectionByIdNoClear.cfg SelectionById.tla               # mutation (a gone commit stays selected): must exit 12
everystate -config UndoGo.cfg UndoGo.tla                                    # the code (Step::go: check, then move): must exit 12 (open finding)
everystate -config UndoGoAtomic.cfg UndoGo.tla                              # a suggested fix (compare-and-swap move): passes
everystate SelectionDetail.tla                                              # the code (follow_selection cancels the older load)
everystate -config SelectionDetailNoCancel.cfg SelectionDetail.tla          # mutation (no cancel on rerun): must exit 12
everystate AutoFetch.tla                                                    # the code (background fetch, gated; a user op stops it and waits)
everystate -config AutoFetchUngated.cfg AutoFetch.tla                       # mutation (start without the busy check): must exit 12
everystate -config AutoFetchUnchecked.cfg AutoFetch.tla                     # mutation (start without re-checking open and shown): must exit 12
everystate -config AutoFetchApplyClosed.cfg AutoFetch.tla                   # mutation (apply the result after close): must exit 12
everystate -config AutoFetchNoWait.cfg AutoFetch.tla                        # mutation (stop the fetch, start the op without waiting): must exit 12
everystate SettingsSave.tla                                                 # the code (one save at a time, dirty re-save): passes
everystate -config SettingsSaveAsWritten.cfg SettingsSave.tla               # the code before (a task per change): must exit 12
everystate -config SettingsSaveAsWrittenNoDisk.cfg SettingsSave.tla         # the code before, no disk failures: must exit 12 on HonestNote
everystate -config SettingsSaveAsWrittenLost.cfg SettingsSave.tla           # the code before, Persisted only: must exit 12 (a lost update)
everystate AutoFetchRetry.tla                                               # the code (count from the last attempt): passes
everystate -config AutoFetchRetryAsWritten.cfg AutoFetchRetry.tla           # the code before (last_fetch on success only): must exit 12
everystate -config AutoFetchReopen.cfg AutoFetchReopen.tla                  # the code (gate per repository path): passes
everystate -config AutoFetchReopenAsWritten.cfg AutoFetchReopen.tla         # the code before (gate per store; close, reopen the folder): must exit 12
everystate LazyTabs.tla                                                     # the code (a tab reads once shown): passes
everystate -config LazyTabsEager.cfg LazyTabs.tla                           # the code before (every tab read at launch): must exit 12
everystate -config LazyTabsCloseNoStart.cfg LazyTabs.tla                    # mutation (close shows the next tab without starting it): must exit 12
everystate HistoryPage.tla                                                  # the code (a page more, read with the limit at its start): passes
everystate -config HistoryPageUnguarded.cfg HistoryPage.tla                 # mutation (every finished load applied): must exit 12
everystate -config HistoryPageNoLoad.cfg HistoryPage.tla                    # mutation (load_more raises the limit, no load): must exit 12
everystate HistorySearch.tla                                                # the code (generation checked at lighting, older git stopped, rerun after a read, a step guarded): passes
everystate -config HistorySearchNoGen.cfg HistorySearch.tla                 # mutation (whatever finishes is lit): must exit 12
everystate -config HistorySearchRefreshUnlights.cfg HistorySearch.tla       # mutation (a read unlights the matches): must exit 12
everystate -config HistorySearchStaleSeek.cfg HistorySearch.tla             # mutation (a step lands whatever happened since it was asked): must exit 12
everystate -config HistorySearchNoKill.cfg HistorySearch.tla                # mutation (superseded searches go on): must exit 12
everystate SearchSeek.tla                                                   # suggested fixes (user selection lets the step go, a failed read and a new query clear Loading…, a rerun keeps the whole list)
everystate -config SearchSeekAsWritten.cfg SearchSeek.tla                   # the code: must exit 12 (open finding)
everystate -config SearchSeekAsWrittenYank.cfg SearchSeek.tla               # GuardUser = FALSE, the code before Search::drop_target: must exit 12 (NoYank)
everystate -config SearchSeekAsWrittenFail.cfg SearchSeek.tla               # the code's failed apply: must exit 12 (open finding, LoadingEnds)
everystate -config SearchSeekAsWrittenDrop.cfg SearchSeek.tla               # DropClears = FALSE, the code before drop_stale_target cleared loading: must exit 12 (LoadingEnds)
everystate -config SearchSeekAsWrittenShrink.cfg SearchSeek.tla             # KeepFull = FALSE, the code before land kept a complete Lit: must exit 12 (LitNoShrink)
everystate HistoryKeyStep.tla                                               # the code (the step keeps its list; a rerun reads as many rows as shown): passes
everystate -config HistoryKeyStepAsWritten.cfg HistoryKeyStep.tla          # the code before (a waiting key step keeps only a row count): must exit 12 (StepInOwnList)
everystate -config HistoryKeyStepRerunCut.cfg HistoryKeyStep.tla           # the code before (a rerun reads the first page only): must exit 12 (ResultsNotCut)
everystate ShaIndex.tla                                                     # the code since round 2 (the build walks the snapshot's tips; the fingerprint tells every walked state apart): passes
everystate -config ShaIndexForward.cfg ShaIndex.tla                         # the code with no change going back and every HEAD seen: passes
everystate -config ShaIndexAsWritten.cfg ShaIndex.tla                       # the code before round 2 (live build, partial fingerprint), now a mutation: must exit 12 (ReadyFresh)
everystate -config ShaIndexAsWrittenPrint.cfg ShaIndex.tla                  # the code, no change going back (a HEAD on an unlisted commit): must exit 12 (open finding, ReadyFresh)
everystate -config ShaIndexAsWrittenShown.cfg ShaIndex.tla                  # the same, what the user sees: must exit 12 (open finding, SettledFresh)
everystate -config ShaIndexAsWrittenAba.cfg ShaIndex.tla                    # the code, every HEAD seen, a change going back: must exit 12 (open finding, ReadyFresh)
everystate -config ShaIndexNoEpoch.cfg ShaIndex.tla                         # mutation (a build is kept after a retarget): must exit 12 (ReadyFresh)
everystate -config ShaIndexKeepFailed.cfg ShaIndex.tla                      # mutation (a failed build stays in the slot): must exit 12 (NoStaleError)
everystate SearchMerge.tla                                                  # the code (message and author walks bound the final part; path walk and id filter bound nothing): passes
everystate -config SearchMergeLive.cfg SearchMerge.tla                      # the code with fairness (N = 3): first() returns, passes
everystate -config SearchMergePathBound.cfg SearchMerge.tla                 # mutation (the path walk's last id bounds the list too): must exit 12 (FirstFinal)
everystate -config SearchMergeUnbounded.cfg SearchMerge.tla                 # mutation (page read once Rows hits are in): must exit 12 (FirstFinal)
everystate -config SearchMergeUnordered.cfg SearchMerge.tla                 # the assumption broken (a walk prints out of the index's order): must exit 12 (FirstFinal)
everystate SearchIds.tla                                                    # the code (fail_ids, want_page cleared by next): passes
everystate -config SearchIdsNoShown.cfg SearchIds.tla                       # land_ids without its shown check: passes (is_newest implies it)
everystate -config SearchIdsDropFail.cfg SearchIds.tla                      # 0.1.13's landing (a failed list dropped), now a mutation: must exit 12 (EndNotStuck)
everystate -config SearchIdsKeepWant.cfg SearchIds.tla                      # mutation (next keeps want_page): must exit 12 (EndNotStuck)
everystate SearchStop.tla                                                   # the code (each walk under stop.child()): passes
everystate -config SearchStopAsWritten.cfg SearchStop.tla                   # mutation (one Stop shared by the walks, the round-1 code): must exit 12 (StoppedEnds)
everystate -config FileViewRefresh.cfg FileViewRefresh.tla                  # the code (an applied read that moves HEAD or the file's change reads the list again): passes
everystate -config FileViewRefreshAsWritten.cfg FileViewRefresh.tla         # the code before (FILE HISTORY read once, at open_file): must exit 12 (ListsDisk)
everystate -config FileViewRefreshAsWrittenWip.cfg FileViewRefresh.tla      # the code before, the work in progress committed: must exit 12 (WipCommittedSelectsIt)
everystate -config FileViewRereadFix.cfg FileViewReread.tla                 # the code (a failure keeps only a Ready list; selects the first row): passes
everystate -config FileViewReread.cfg FileViewReread.tla                    # the code before (a failed re-read returns): must exit 12 (NotStuck)
everystate -config FileViewRereadSelected.cfg FileViewReread.tla            # the code before, Selected only: must exit 12 (Selected)
everystate -config WorkspaceSaveQuit.cfg WorkspaceSaveQuit.tla              # the code (tmp file + rename, and a write at quit): passes
everystate -config WorkspaceSaveQuitAsWritten.cfg WorkspaceSaveQuit.tla     # the first version (std::fs::write off the engine thread): must exit 12 (WholeFile)
everystate -config WorkspaceSaveQuitBefore.cfg WorkspaceSaveQuit.tla        # the code before the batch (write on the engine thread): passes
everystate -config WorkspaceSaveQuitNoQuitWrite.cfg WorkspaceSaveQuit.tla   # mutation (no write at quit): must exit 12 (Newest)
everystate -config WorkspaceSaveQuitNotAtomic.cfg WorkspaceSaveQuit.tla     # mutation (a write at quit, std::fs::write): must exit 12 (WholeFile, a crash mid-write)
everystate -config FetchNoReload.cfg FetchNoReload.tla                      # the code (refs after the fetch vs the snapshot shown): passes
everystate -config FetchNoReloadAsWritten.cfg FetchNoReload.tla             # the first version (fetched_refs before vs after): must exit 12 (Fresh)
everystate -config FetchNoReloadBefore.cfg FetchNoReload.tla                # the code before the batch (every fetch read again): passes
everystate -config WorkspaceQuitRace.cfg WorkspaceQuitRace.tla            # the code (lock + seq check; save task still writing during the quit): passes
everystate -config WorkspaceQuitRaceUnguarded.cfg WorkspaceQuitRace.tla   # mutation (no seq check): must exit 12 (Newest)
everystate -config WorkspaceQuitRaceUnlocked.cfg WorkspaceQuitRace.tla    # mutation (no lock: one shared .tmp): must exit 12 (WholeFile)
everystate -config FetchLoadsRace.cfg FetchLoadsRace.tla                   # the code before (fetched vs the snapshot only): must exit 12 (Fresh)
everystate -config FetchLoadsRaceInFlight.cfg FetchLoadsRace.tla           # the code (also read again while a load is in flight): passes
everystate -config Watcher.cfg Watcher.tla                                 # the code (the file-system watcher, A2): passes
everystate -config WatcherHidden.cfg Watcher.tla                           # mutation (hidden tabs watched too): must exit 12 (NeverHidden)
everystate -config WatcherNoBusyGate.cfg Watcher.tla                       # mutation (fires during an operation): must exit 12 (QuietDuringOp)
everystate -config WatcherNoGeneration.cfg Watcher.tla                     # mutation (every finished load applied): must exit 12 (NoStaleOverOp)
everystate -config WatcherNoCloseStop.cfg Watcher.tla                      # mutation (keeps polling after close): must exit 12 (NeverClosed)
everystate -config WatcherNoDebounce.cfg Watcher.tla                       # mutation (one read per write): must exit 12 (OneForBurst)
everystate -config WatcherFirstReadSignFirst.cfg WatcherFirstRead.tla    # the code (every load signs before reading, Snapshot::load_signed): passes
everystate -config WatcherFirstRead.cfg WatcherFirstRead.tla             # mutation (the first version: a load before the first apply signs after reading): must exit 12 (Fresh)
everystate -config StashById.cfg StashById.tla                           # the code (stash@{n} looked up, then a second git acts on it): must exit 12 (Right, open finding)
everystate -config StashByIdCommit.cfg StashById.tla                     # a suggested fix (act by the commit / re-check in the same step): passes
everystate -config IndexLockRepair.cfg IndexLock.tla                     # the code (no load takes index.lock; the idle watcher's repair does, under index_writer): passes
everystate -config IndexLockRepairNoMutex.cfg IndexLock.tla              # mutation (the repair without the per-repository lock): must exit 12 (OwnReadNeverFailsOp)
everystate -config IndexLockRepairTerminal.cfg IndexLock.tla             # the code, a terminal's git: must exit 12 (TerminalUnharmed; the accepted residual: only a stale index is repaired, at most every 10 s)
everystate -config IndexLockOptional.cfg IndexLock.tla                   # loads alone (GIT_OPTIONAL_LOCKS=0 on every read, no refresh, no repair): passes
everystate -config IndexLock.cfg IndexLock.tla                           # mutation (the first fix round: every load's update-index --refresh takes index.lock): must exit 12 (OwnReadNeverFailsOp)
everystate -config IndexLockTerminal.cfg IndexLock.tla                   # mutation (the same), a terminal's git: must exit 12 (TerminalUnharmed)
everystate -config IndexLockMutex.cfg IndexLock.tla                      # the first fix round with the lock (ops wait for its refresh), OwnReadNeverFailsOp alone: passes
everystate -config BranchDeleteRecheck.cfg BranchDelete.tla              # the code (the commits counted checked again in the delete's own step, compare-and-delete): passes
everystate -config BranchDelete.cfg BranchDelete.tla                     # mutation (the first version: counted before the alerts, -D after): must exit 12 (ForceNamed)
everystate IndexMutex.tla                                                  # the code (repair_index's try_lock against index_writer, each step apart): passes
everystate -config IndexMutexNoTryLock.cfg IndexMutex.tla                 # mutation (the repair trusts the tick's busy gate, no try_lock): must exit 12 (OwnNeverFailsOp)
everystate BranchDeleteWindow.tla                                          # the code (Tips::read, worktree list, then update-ref -d on the tip alone): must exit 12 (ForceNamed; open finding)
everystate -config BranchDeleteWindowAtomic.cfg BranchDeleteWindow.tla    # a suggested fix (one update-ref --stdin transaction verifying HEAD and the upstream): passes
everystate -config InProgress.cfg InProgress.tla                           # the code (an operation that stops stays in progress; Continue rechecks in its operation): passes
everystate -config InProgressAutoAbort.cfg InProgress.tla                  # mutation (the code before: abort on stop): must exit 12 (NoAutoAbort)
everystate -config InProgressNoRecheck.cfg InProgress.tla                  # mutation (Continue trusts the shown count): must exit 12 (ContinueClean)
everystate -config InProgressUngated.cfg InProgress.tla                    # mutation (Continue outside run_then): must exit 12 (OneAtATime)
everystate -config InProgressNoMarker.cfg InProgress.tla                   # mutation (the signature without MERGE_HEAD and the rebase folders): must exit 12 (BannerTrue)
everystate -config PartialStage.cfg PartialStage.tla                       # the code (reread inside index_writer, copy before discard, git apply): passes
everystate -config PartialStageNoRecheck.cfg PartialStage.tla              # mutation (the patch cut from the diff shown): must exit 12 (OnlyChosen)
everystate -config PartialStageRecheckOutsideLock.cfg PartialStage.tla     # mutation (reread before taking index_writer): must exit 12 (OnlyChosen)
everystate -config PartialStageCopyAfter.cfg PartialStage.tla              # mutation (discard, then stash): must exit 12 (DiscardCopied)
everystate -config StashStopGen.cfg StashStop.tla                          # the code (only a read started after the stop, Loads.stash_from, clears it): passes
everystate -config StashStop.cfg StashStop.tla                             # mutation (the code before: any applied read with no conflict clears Progress.stash): must exit 12 (StashBanner)
everystate -config TakeFileRecheck.cfg TakeFile.tla                        # the code (refuse when ls-files -u lists nothing for the path): passes
everystate -config TakeFile.cfg TakeFile.tla                               # mutation (the code before: no stage for the side is read as deleted, git rm): must exit 12 (NoSurpriseDelete)
everystate -config TakeConfirmStages.cfg TakeConfirm.tla                  # the code (edited_since_stop: compare with the conflict git writes from the index stages), the stop made while the tab was hidden: passes
everystate -config TakeConfirm.cfg TakeConfirm.tla                        # mutation (the code before: a hash remembered at the first applied read), the stop made while the tab was hidden or githago closed: must exit 12 (NoSilentReplace)
everystate -config TakeConfirmShown.cfg TakeConfirm.tla                   # the same mutation, githago showing the repository before the stop and edits only after it lists the conflict: passes
everystate -config TakeConfirmWindow.cfg TakeConfirmWindow.tla            # the code (edited_since_stop at the click, take_file later in run, nothing ties them): must exit 12 (NoSilentReplace; open finding)
everystate -config TakeConfirmWindowRecheck.cfg TakeConfirmWindow.tla     # a suggested fix (take_file re-hashes in the work closure, refuses when the blob differs from the one checked): passes
everystate -config StashRowsAsWritten.cfg StashRows.tla                   # the code (a waiting key step applied at row `at` of a list a page landing wove stashes into): must exit 12 (StepLands; open finding)
everystate -config StashRowsAsWrittenScroll.cfg StashRows.tla             # the code (pending_scroll pages on for a stash no longer listed): must exit 12 (NoPagingForGone; open finding)
everystate StashRows.tla                                                  # the code before the review round's fix: a suggested fix (the step anchored on its row's id; pending_scroll re-checks the stash list): passes
everystate StashRowsByTime.tla                                            # the code (placement by time, the anchor, the recheck): passes PageAppends, NoPagingForGone, ScrollEnds
everystate -config StashRowsByTimeYank.cfg StashRowsByTime.tla            # the code (select does not let pending_scroll go): must exit 12 (RevealNoYank; open finding)
everystate -config StashRowsByTimeLost.cfg StashRowsByTime.tla            # the code (`len > at` applies the step when an older load wove a new stash in above): must exit 12 (StepLands; open finding)
everystate -config StashRowsByTimeOverride.cfg StashRowsByTime.tla        # the code (select_stash does not let a waiting key step go): must exit 12 (StepNoOverride; open finding)
everystate -config StashRowsByTimeFixed.cfg StashRowsByTime.tla           # suggested fixes (BelowCheck, SelectClearsScroll, PressClearsStep): passes all six
everystate -config StashRowsByTimeHoldBack.cfg StashRowsByTime.tla        # mutation (the earlier hold-back placement): must exit 12 (PageAppends)
everystate -config StashRowsByTimeNoRecheck.cfg StashRowsByTime.tla       # mutation (follow_pages pages on without re-checking the stash list): must exit 12 (NoPagingForGone)
everystate -config StashRowsByTimeNoAnchor.cfg StashRowsByTime.tla        # mutation (the step applied at row `at`, no anchor): must exit 12 (StepLands)
everystate -config StashRowsByTimeCode.cfg StashRowsByTime.tla           # the code after the stash-graph fix round (select / select_stash_row let pending_scroll go): passes PageAppends, NoPagingForGone, RevealNoYank, ScrollEnds
everystate -config StashRowsByTimeCodeLost.cfg StashRowsByTime.tla       # the same code: must exit 12 (StepLands; open finding, `len > at`)
everystate -config StashRowsByTimeCodeOverride.cfg StashRowsByTime.tla   # the same code: must exit 12 (StepNoOverride; open finding, select_stash keeps Marks.pending)
everystate -config StashLanes.cfg StashLanes.tla                         # the code before e1f2c7f's fork fix (graph::layout_kinds): must exit 12 (AllTheWay; fixed)
everystate -config StashLanesFix.cfg StashLanes.tla                      # the code since e1f2c7f (a fork skips lanes only a stash's line waits in): passes
everystate -config StashLanesFix5.cfg StashLanes.tla                     # the same fix at five rows: passes
everystate -config StashLanesBefore.cfg StashLanes.tla                   # mutation (the layout before the review round): must exit 12 (OwnLane)
everystate StashReach.tla                                                  # the code (weave_stashes: a listed base is the parent, however far below), more may follow: passes
everystate -config StashReachLast.cfg StashReach.tla                       # the code, the whole history loaded: passes
everystate -config StashReachBefore.cfg StashReach.tla                     # the code before (e1f2c7f: a base not loaded keeps its lane): must exit 12 (NoDashToBottom)
everystate -config StashReachNone.cfg StashReach.tla                       # mutation (every stash stands alone): must exit 12 (ListedDrawn)
everystate AvatarCache.tla                                                 # a variant (the portrait map never cleared): passes
everystate -config AvatarCacheRekey.cfg AvatarCache.tla                    # a variant (clearing the map forgets the answered checks too): passes
everystate -config AvatarCacheAsWritten.cfg AvatarCache.tla                # the code before (avatars cleared past AVATARS_MAX, checks kept): must exit 12 (Portrait; fixed)
everystate -config AvatarCacheEvict.cfg AvatarCache.tla                    # the code (past AVATARS_MAX only the listed rows' authors stay): passes
everystate -config ZoomPill.cfg ZoomPill.tla                             # the code (shell::zoom_indicator, with motion): passes
everystate -config ZoomPillReduced.cfg ZoomPill.tla                      # the code under reduced motion: passes
everystate -config ZoomPillUnchecked.cfg ZoomPill.tla                    # mutation (the hold's step == mine test dropped): must exit 12 (ShownDuringHold)
everystate -config ZoomPillFadeUnchecked.cfg ZoomPill.tla                # mutation (the fade task's step == mine test dropped): must exit 12 (ShownDuringHold)
everystate -config ZoomSettleAsWritten.cfg ZoomSettle.tla                # the code (history's `settling`, keys every 2 frames, layouts within 2): must exit 12 (NoGlideOnZoom; open finding)
everystate -config ZoomSettleAsWrittenTwoPresses.cfg ZoomSettle.tla      # the code (two presses about 117 ms apart): must exit 12 (NoGlideOnZoom; open finding)
everystate -config ZoomSettleAsWrittenSlow.cfg ZoomSettle.tla            # the code (one press, layout 10 frames late): must exit 12 (NoGlideOnZoom; open finding)
everystate -config ZoomSettleChoiceAsWritten.cfg ZoomSettle.tla          # the code (choice's 100 ms `settle`): must exit 12 (NoGlideOnZoom; open finding)
everystate -config ZoomSettleGen.cfg ZoomSettle.tla                      # suggested fix A (a timer clears only its own step's flag), layouts within 2 frames: passes
everystate -config ZoomSettleGenSlow.cfg ZoomSettle.tla                  # fix A with a layout 10 frames late: must exit 12 (NoGlideOnZoom)
everystate -config ZoomSettle.cfg ZoomSettle.tla                         # suggested fix B (on_layout compares the zoom it last laid out at; no timer): passes
everystate -config ZoomAnchorAsWritten.cfg ZoomAnchor.tla                # the code (commit_list's re-scroll to visible.0): must exit 12 (TopKept; open finding)
everystate -config ZoomAnchor.cfg ZoomAnchor.tla                         # suggested fix (first row in view with its cut, or no re-scroll): passes
everystate -config FileHistoryReturnAsWritten.cfg FileHistoryReturn.tla  # the code before review round 2 (Return::Still did nothing): must exit 12 (VisibleWhenOpen)
everystate -config FileHistoryReturn.cfg FileHistoryReturn.tla           # the code since round 2 (DiffMotion::rest: opacity 1, TranslateX 0, closing None): passes
everystate -config FileHistorySeek.cfg FileHistorySeek.tla               # the code (open_file selects the diff's commit, pages until listed): passes
everystate -config FileHistorySeekOnePage.cfg FileHistorySeek.tla        # mutation (a page more does not page on): must exit 12 (FindsIt)
everystate -config FileHistorySeekStays.cfg FileHistorySeek.tla          # the code, Try again / a watcher re-read: must exit 12 (StaysOnIt; open finding)
everystate -config FileHistorySeekBlame.cfg FileHistorySeek.tla          # the code before round 2, Blame on a commit not in the file's log: must exit 12 (BlameNamesIt; model of the old blame rev)
everystate -config FileHistoryBlameAt.cfg FileHistoryBlameAt.tla         # the code since round 3 (blame_target, Blame waits while seeking, an Err landing clears seeking): passes
everystate -config FileHistoryBlameAtRound1.cfg FileHistoryBlameAt.tla   # the round-1 rev (unselected blames HEAD): must exit 12 (NeverHeadUnderX)
everystate -config FileHistoryBlameAtStuck.cfg FileHistoryBlameAt.tla    # mutation errKeepsSeeking (the code before round 3, a re-read failing mid-search): must exit 12 (BlameNotStuck)
everystate -config CommitPaneFollow.cfg CommitPaneFollow.tla             # the code since round 4 (switch_file keeps the shown commit as origin): passes
everystate -config CommitPaneFollowAsWritten.cfg CommitPaneFollow.tla    # the code before round 4 (switch_file, list Loading: commit() is None): must exit 12 (KeepsCommit)
everystate -config CommitPaneFollowAsWrittenReread.cfg CommitPaneFollow.tla  # the code before round 4: must exit 12 (NoReread)
everystate -config CommitPaneFollowAsWrittenDetail.cfg CommitPaneFollow.tla  # the code before round 4, DetailIsPane only (detail_read guard): passes
everystate -config CommitPaneFollowNoGuard.cfg CommitPaneFollow.tla      # mutation (a detail read lands whatever its number): must exit 12 (DetailIsPane)
everystate -config WorktreePass.cfg WorktreePass.tla                      # the code after round 2 (force from Refresh only; a changed key during a pass reruns): passes
everystate -config WorktreePassAsWritten.cfg WorktreePass.tla              # the code before round 2 (every Origin::User read forced a pass): must exit 12 (Throttled)
everystate -config WorktreePassAsWrittenStale.cfg WorktreePass.tla         # the code before round 2 (a watcher read during a pass was dropped): must exit 12 (OnHead)
everystate -config WorktreePassNoKeyAgain.cfg WorktreePass.tla             # mutation of the fix (no rerun on a changed key): must exit 12 (OnHead)
everystate -config WorktreePassGone.cfg WorktreePassGone.tla               # the code after round 3 (the empty-candidates branch sets `again` while a pass runs): passes
everystate -config WorktreePassGoneAsWritten.cfg WorktreePassGone.tla      # the code before round 3 (the empty branch leaves `again` alone): must exit 12 (OnList)
everystate -config WorktreePassReturn.cfg WorktreePassReturn.tla           # the code after round 4 (the empty branch always forgets `WipPass.key` and `started`): passes
everystate -config WorktreePassReturnAsWritten.cfg WorktreePassReturn.tla  # the code before round 4 (forgot the key only while a pass runs): must exit 12 (OnList)
everystate -config WorktreePassLand.cfg WorktreePassLand.tla              # the code after round 5 (R3 stale landing, R4 forget; two worktrees): passes
everystate -config WorktreePassLandBefore.cfg WorktreePassLand.tla        # the code before R3 (a stale pass sets `wips`): must exit 12 (NoStaleRows)
everystate -config WorktreePassLandKeyWhileRunning.cfg WorktreePassLand.tla # mutation (`p.key` replaced while a pass runs): must exit 12 (OnList)
everystate -config WorktreeReadLimit.cfg WorktreeReadLimit.tla            # a suggested fix (the read set is not pruned to the listed candidates): passes
everystate -config WorktreeReadLimitAsWritten.cfg WorktreeReadLimit.tla   # the code (R2, pruned to the pass's candidates): must exit 12 (FirstOnly, open finding)
everystate -config WorktreeKeyStep.cfg WorktreeKeyStep.tla                 # a suggested fix (wait for a commit past the anchor): passes
everystate -config WorktreeKeyStepAsWritten.cfg WorktreeKeyStep.tla        # the code (wait for the listed length): must exit 12 (StepMoves, open finding)
everystate GraphInkBranch.tla                                              # a suggested fix (best-ranking strand at a branch point; the trunk's name ranks 0 from a merge subject): passes
everystate -config GraphInkBranchAsWritten.cfg GraphInkBranch.tla          # the code (graph::inks, Branch): must exit 12 (TrunkIsLaneZero, open finding)
everystate -config GraphInkBranchJoin.cfg GraphInkBranch.tla               # the code's branch-point rule alone: must exit 12 (TrunkIsLaneZero, open finding)
everystate -config GraphInkBranchSubject.cfg GraphInkBranch.tla            # the code's subject rank alone: must exit 12 (TrunkIsLaneZero, open finding)
everystate -config GraphInkBranchRenameAlways.cfg GraphInkBranch.tla       # mutation (a ref always renames the strand): must exit 12
everystate InsightsLines.tla                                               # the code since round 2 (Try again counts under `shown_key`): passes
everystate -config InsightsLinesAsWritten.cfg InsightsLines.tla            # round 1's code (retry_lines keyed from the choosers and the snapshot): must exit 12 (DoneTrue)
everystate -config InsightsLinesNoGuard.cfg InsightsLines.tla              # mutation (no lines_is_newest): must exit 12 (LinesOfShown)
everystate -config InsightsLinesKeepAsked.cfg InsightsLines.tla            # mutation (close_insights keeps Run.asked): must exit 13 (LinesSettle)
everystate InsightsRefs.tla                                                # the code since round 2 (Branches and tags built from the snapshot's refs): passes
everystate -config InsightsRefsAsWritten.cfg InsightsRefs.tla              # round 1's code, Current branch (refs in the Stats, cached by HEAD's commit): must exit 12 (RefsNow)
everystate -config InsightsRefsAsWrittenAll.cfg InsightsRefs.tla           # round 1's code, All branches (a rename keeps every target): must exit 12 (RefsNow)
everystate -config InsightsRefsAsWrittenRace.cfg InsightsRefs.tla          # round 1's code, git reading a newer disk than the key: must exit 12 (RefsNow)
everystate -config InsightsRefsKeyRefs.cfg InsightsRefs.tla                # a candidate fix (the Key holds the snapshot's refs), no git/disk race: passes
everystate -config InsightsRefsKeyRefsRace.cfg InsightsRefs.tla            # the same candidate with the race: must exit 12 (RefsNow)
everystate InsightsTips.tla                                                # a suggested fix (read_tips reads the missing shas themselves): passes
everystate -config InsightsTipsAsWritten.cfg InsightsTips.tla              # the code (for-each-ref over refs; a sha it did not return is filed None for the session): must exit 12 (RowsNow, open finding)
everystate SidebarFocusWalk.tla                                            # the code (a newer focus request cancels the wait): passes
everystate -config SidebarFocusWalkAsWritten.cfg SidebarFocusWalk.tla      # mutation (a wait nothing cancels, the code before the fix): must exit 12 (NoSteal)
everystate SidebarKeyRefs.tla                                              # the code (KeyRefs::bound_at on recycled virtual_list cells): passes
everystate -config SidebarKeyRefsNoMade.cfg SidebarKeyRefs.tla             # mutation (take ignores which cell put the key): must exit 12
everystate DiffInset.tla                                                   # the code (0.1.11 diff_clearance / Placement.over_diff), laid out: passes ClearWhenSettled, NoRoomWhenClear
everystate -config DiffInsetTransient.cfg DiffInset.tla                    # the code before the row's on_layout catches up (one layout): must exit 12 (ClearAlways; not a finding)
everystate -config DiffInsetSettings.cfg DiffInset.tla                     # the code against brief 2.3 (0 under Settings): must exit 12 (NoRoomWithoutDock; open finding, not visible)
everystate -config DiffInsetSettingsOff.cfg DiffInset.tla                  # suggested fix (diff_clearance reads prefs.shown): passes
everystate -config DiffInsetAlways.cfg DiffInset.tla                       # the code before (0.1.10's constant .pb(CLEARANCE)): must exit 12 (NoRoomWhenClear)
everystate -config DiffInsetUnzoomed.cfg DiffInset.tla                     # mutation (room not through zf): must exit 12 (ClearWhenSettled)
everystate -config DiffInsetWitness.cfg DiffInset.tla                      # witness (a laid-out dock clear of the diff is reachable): must exit 12 (NeverClear)
everystate -config DiffZoomEndAsWritten.cfg DiffZoomEnd.tla                # the code before fix round 2 (y * zoom / old): must exit 12 (ZoomKeepsEnd)
everystate -config DiffZoomEnd.cfg DiffZoomEnd.tla                         # suggested fix (an offset at the end stays at the new end): passes
everystate -config DiffZoomEndNoInset.cfg DiffZoomEnd.tla                  # mutation (no inset): must exit 12 (EndClear)
everystate -config DiffZoomProbe.cfg DiffZoomProbe.tla                     # fix round 2's end probe (since removed), inset binding already at the new zoom: must exit 12 (ZoomKeepsEnd)
everystate -config DiffZoomProbeAssumed.cfg DiffZoomProbe.tla              # the probe under the ordering the fix round assumed (probe before inset and rows move): passes
everystate -config DiffZoomProbeReport.cfg DiffZoomProbe.tla               # suggested fix (at_end from the last settled on_scroll report): passes
everystate -config DiffZoomProbeReportNoInset.cfg DiffZoomProbe.tla        # mutation of the fix (no inset): must exit 12 (EndClear)
everystate DiffZoomReport.tla                                              # the code (fix round 3: at_end kept from on_scroll, nsh's round order): passes
everystate -config DiffZoomReportAnyOrder.cfg DiffZoomReport.tla           # mutation (the report may run before the zoom effect): must exit 12 (ZoomKeepsEnd)
everystate RailSlide.tla                                                    # the code (0.1.18: the first read and the pane held to the rail's slide end): passes
everystate -config RailSlideRemount.cfg RailSlide.tla                      # the code with the fill's owner gone (not seen): must exit 13 (Settles; the safety timeout died with its owner)
everystate -config RailSlideRemountRoot.cfg RailSlide.tla                  # suggested hardening (the safety timeout under the workspace's owner): passes
everystate -config RailSlideNoCancel.cfg RailSlide.tla                     # mutation (the end task outlives a re-aim): must exit 12 (NoStall)
everystate -config RailSlideNoHold.cfg RailSlide.tla                       # the code before (the first read lands when read): must exit 12 (NoStall)
everystate -config RailSlideNoSafety.cfg RailSlide.tla                     # mutation (no safety timeout, owner gone): must exit 13 (Settles)
everystate -config ColumnEdgeHotAsWritten.cfg ColumnEdgeHot.tla           # the code (no cleanup when the body strips unmount): must exit 12 (GripTruthful; open finding)
everystate -config ColumnEdgeHotAsWrittenSave.cfg ColumnEdgeHot.tla       # the code, DropSaves only: must exit 12 (a strip's drag is never saved; open finding)
everystate -config ColumnEdgeHot.cfg ColumnEdgeHot.tla                    # suggested fix (the overlay's cleanup clears a strip's hover and ends a strip's drag): passes
everystate -config ColumnEdgeHotHoverOnly.cfg ColumnEdgeHot.tla           # mutation of the fix (hover cleared, drag left): must exit 12 (DropSaves)
everystate -config StripWheelAsWritten.cfg StripWheel.tla                 # the code (a strip's wheel from scrolled.offset): must exit 12 (Follows; open finding)
everystate -config StripWheelAsWrittenInFlight.cfg StripWheel.tla         # the code, no remount: must exit 12 (Follows; two wheels before a report)
everystate -config StripWheel.cfg StripWheel.tla                          # suggested fix (aim from the last target, hold reports, reset on mount): passes
everystate -config StripWheelAimNoHold.cfg StripWheel.tla                 # mutation of the fix (reports always taken): must exit 12 (Follows)
everystate -config StripWheelAimNoReset.cfg StripWheel.tla                # mutation of the fix (no reset when a list mounts): must exit 12 (Follows)
everystate -config StripWheelHoldAsWritten.cfg StripWheelHold.tla         # the code, round 2 (hold drops other moves' reports; timer only clears holding): must exit 12 (Follows; open finding)
everystate -config StripWheelHoldResyncOnly.cfg StripWheelHold.tla        # partial fix (timer lets go onto the latest report): must exit 12 (Follows)
everystate -config StripWheelHold.cfg StripWheelHold.tla                  # suggested fix (hold ends on the report of the last target; timer resyncs): passes
everystate -config StripWheelHoldNoHold.cfg StripWheelHold.tla            # mutation (no hold): must exit 12 (Follows)
everystate -config StripWheelHoldFrameAsWritten.cfg StripWheelHoldFrame.tla  # the code, round 3 (a key step lands in the frame of a strip's ScrollTo): must exit 12 (Follows; open finding)
everystate -config StripWheelHoldFrame.cfg StripWheelHoldFrame.tla        # suggested fix (the reveal effect ends the hold before scroll_to_index): passes
everystate -config RepoAccentAsWritten.cfg RepoAccent.tla                 # the code (0.1.20: the launch accent from the saved index, the window's cache from `active`), the shown tab's folder gone: must exit 12 (TokensFollowShown; open finding)
everystate -config RepoAccentPresent.cfg RepoAccent.tla                   # the code, every saved tab present: passes
everystate -config RepoAccentPresentReduced.cfg RepoAccent.tla            # the code under reduced motion: passes
everystate -config RepoAccent.cfg RepoAccent.tla                          # suggested fix (App() falls back to the first tab, as Workspace::new): passes
everystate -config RepoAccentMount.cfg RepoAccent.tla                     # suggested fix (window() installs once at mount): passes
everystate -config RepoAccentUnbatched.cfg RepoAccent.tla                 # mutation (shown set a commit before the install): must exit 12 (TokensFollowShown)
everystate -config RepoAccentNoPickEffect.cfg RepoAccent.tla              # mutation (no effect on shown and prefs): must exit 12 (TokensFollowShown)
everystate -config SidebarEdge.cfg SidebarEdge.tla                        # the code (0.1.20 sidebar edge; nsh delivers the release to a gone pane's handle, its host being window()): passes
everystate -config SidebarEdgeNoReach.cfg SidebarEdge.tla                 # the code if no release reached a gone pane (as for the history's strips): must exit 12 (DropSaves; not a finding today)
everystate -config SidebarEdgeCleanup.cfg SidebarEdge.tla                 # suggested hardening (the pane's cleanup ends its edge's drag), no release reaching: passes
everystate -config SidebarEdgeNoClear.cfg SidebarEdge.tla                 # mutation (end() leaves `live` set): must exit 12 (DropSaves)
everystate -config KeymapReloadAsWritten.cfg KeymapReload.tla           # round 1's code (watcher read and save race on keymap.json): must exit 12 (NoRevert)
everystate -config KeymapReloadGenOnly.cfg KeymapReload.tla             # fix A alone (a generation drops reads started before an edit): must exit 12 (NoRevert)
everystate -config KeymapReloadSeenOnly.cfg KeymapReload.tla            # fix B alone (keymap_seen from every successful write): must exit 12 (NoRevert)
everystate -config KeymapReload.cfg KeymapReload.tla                    # round 2: now the code (A and B): passes
everystate -config KeymapReloadHand.cfg KeymapReload.tla                # the code and the fix: a save writes over an unread hand edit: must exit 12 (HandEditKept; open finding, minor)
everystate -config KeyBindOrderAsWritten.cfg KeyBindOrder.tla           # round 1's code (keys::bind remakes the history's keys newest on a keymap reload): must exit 12 (FileArrowsWork)
everystate -config KeyBindOrderNoReload.cfg KeyBindOrder.tla            # the code with no hand edit (recording only): passes
everystate -config KeyBindOrder.cfg KeyBindOrder.tla                    # round 2: now the code (bind_while, live = browsing, tracked): passes
everystate -config KeyBindListAsWritten.cfg KeyBindList.tla             # the code (0.1.22 round 2: a reload remakes the history's ↓ over a focused file list in the details/changes/stash): must exit 12 (ListArrowsWork; open finding)
everystate -config KeyBindListNoReload.cfg KeyBindList.tla              # the code, no reload: the palette closes after the row got the keyboard back: must exit 12 (ListArrowsWork; ordering not confirmed)
everystate -config KeyBindList.cfg KeyBindList.tla                      # round 3: now the code (the history's keys not live while a file list has the keyboard): passes
everystate -config KeyBindCount.cfg KeyBindCount.tla                    # round 3, the code step by step (Focusing.lists counter, two lists, focus events and effects in any order): passes
everystate -config KeyBindCountAsWritten.cfg KeyBindCount.tla           # round 2's code (live does not read lists): must exit 12 (ListArrowsWork)
everystate -config KeyBindCountOneList.cfg KeyBindCount.tla             # mutation: only one of file_list / tree_list calls hold_keyboard: must exit 12 (ListArrowsWork)
everystate -config KeyBindCountNoCleanup.cfg KeyBindCount.tla           # mutation: hold_keyboard without its cleanup: must exit 12 (HistoryKeysWork)
everystate SharedFlight.tla                                                 # the code (shared element flights: keys per repository, a flying view unkeyed, the name keyed for its first frame, twins only with nothing open)
everystate -config SharedFlightNameKeyedAsWritten.cfg SharedFlight.tla      # the design as first written (the header's name left keyed): must exit 12 (NoReverseToRow)
everystate -config SharedFlightNoRepoAsWritten.cfg SharedFlight.tla         # the design as first written (keys without the repository): must exit 12 (NoFlightAcrossRepos)
everystate -config SharedFlightFlyingKeyedAsWritten.cfg SharedFlight.tla    # the design as first written (a flying view keyed): must exit 12 (StartsAtRest)
everystate -config SharedFlightTwinsKeptAsWritten.cfg SharedFlight.tla      # the design as first written (twins kept under an open diff): must exit 12 (NoFlightWithinPane)
everystate -config SharedFlightFirstFrame.cfg SharedFlight.tla              # the code with input in the frame that made a view: must exit 12 (StartsAtRest; open finding, a one-frame window)
everystate -config SharedFlightTwins.cfg SharedFlightTwins.tla           # a twin keyed in the commit it is made in (the code before the review): must exit 12 (NoFlightIntoTwin; rows fly into rows)
everystate -config SharedFlightTwinsKeyLate.cfg SharedFlightTwins.tla    # the code now (a twin keyed from the frame after it is made or re-keyed): passes
everystate SharedFlightRekey.tla                                          # the lead's re-key timer, main thread within the 60 ms margin: passes
everystate -config SharedFlightRekeyLag.cfg SharedFlightRekey.tla        # main thread 100 ms behind: must exit 12 (StartsAtRest; finding, timing margin)
everystate -workers auto -config ChecksAhead.cfg ChecksAhead.tla          # 0.1.30 (on_prefetch rows asked behind those in view): passes
everystate -workers auto -config ChecksAheadAheadFirst.cfg ChecksAhead.tla # mutation (take drains the rows ahead first): must exit 12 (InViewFirst)
everystate -workers auto -config ChecksAheadNoQuietGuard.cfg ChecksAhead.tla  # mutation (want_ahead without its quiet check): must exit 12 (QuietSilent)
everystate -workers auto -config ChecksAheadDup.cfg ChecksAhead.tla       # the code, NoDup: must exit 12 (an id let go by keep while queued is queued again; pre-existing, minor)
everystate -workers auto -config ChecksAheadDupBefore.cfg ChecksAhead.tla # 0.1.29 (no prefetch), NoDup: must exit 12 (the same duplicate before the change)
everystate -config MouseBackPressAsWritten.cfg MouseBackPress.tla         # 0.1.30 mouse Back (Settings closed before any dialog check): must exit 12 (DialogStays; open finding)
everystate -config MouseBackPress.cfg MouseBackPress.tla                  # suggested fix (press returns with the shown repository's dialog up or a shortcut recording): passes
everystate -config MouseBackPressNoRecording.cfg MouseBackPress.tla       # mutation of the fix (no recording check): must exit 12 (DialogStays)
everystate -config MouseBackPressUnguardedPane.cfg MouseBackPress.tla     # mutation of the code (the pane's Back without its store.prompt check): must exit 12 (DialogStays)
everystate -config MouseBackSlot.cfg MouseBackSlot.tla                    # 0.1.30 MouseBack slot under window()'s one dynamic (old and new pane in either order): passes
everystate -config MouseBackSlotOverlap.cfg MouseBackSlot.tla             # the same token scheme if a pane outlived the next one made: must exit 12 (ShownHeard; latent, not reachable today)
everystate -config MouseBackSlotCounter.cfg MouseBackSlot.tla             # hardening (tokens from a counter that never goes back), overlapping panes: passes
everystate -config StripBottom.cfg StripBottom.tla                        # 0.1.30 (content from on_content_size_change, no rows guard), NoStuckPast: passes
everystate -config StripBottomShort.cfg StripBottom.tla                   # 0.1.30, NoShort: must exit 12 (a strip wheel between a page and its size report stops at the old bottom; open finding, minor)
everystate -config StripBottomBefore.cfg StripBottom.tla                  # 0.1.29 (rows guard), NoStuckPast: must exit 12 (A8f, fixed by 0.1.30)
everystate -config StripBottomBeforeShort.cfg StripBottom.tla             # 0.1.29, NoShort: passes
everystate -config StripBottomRowsClamp.cfg StripBottom.tla               # suggested fix (rows kept and set by the size report, which pulls the aim back), NoShort: passes
everystate -config StripBottomRowsClampPast.cfg StripBottom.tla           # suggested fix, NoStuckPast: passes
everystate SidebarTabFocus.tla                                             # 0.1.39 round 2, the code (the field row counts as "within"; every show clears filter_wanted): passes
everystate -config SidebarTabFocusAsWritten.cfg SidebarTabFocus.tla        # 0.1.39 round 1 as a mutation (caret in a field, a show hides it): must exit 12 (NeverHidden)
everystate -config SidebarTabFocusNoHeld.cfg SidebarTabFocus.tla           # mutation (show never moves the keyboard): must exit 12 (NeverHidden)
everystate -config SidebarTabFocusBatch.cfg SidebarTabFocus.tla            # round 1 (no ClearWish), two keys in one turn: must exit 12 (NoStaleFilter)
everystate -config SidebarTabFocusBatchClear.cfg SidebarTabFocus.tla       # the same with every show clearing filter_wanted (the code): passes
everystate -config SidebarTabFocusLate.cfg SidebarTabFocus.tla             # round 1 if a layout event came after a later key: must exit 12 (NoStaleFilter)
everystate -config SidebarTabFocusLateClear.cfg SidebarTabFocus.tla        # the same with every show clearing filter_wanted: passes
everystate -config StashDropFocusAsWritten.cfg StashDropFocus.tla          # 0.1.39 round 1 as a mutation (at from the whole list, keys from the filtered one): must exit 12 (NextShown)
everystate -config StashDropFocusSkip.cfg StashDropFocus.tla               # 0.1.39 round 2, the code (local_rows' LocalAt rule: skip at, find shown), no push: passes
everystate -config StashDropFocusSkipPush.cfg StashDropFocus.tla           # the code with a stash pushed elsewhere mid-drop: must exit 12 (NextShown; open finding, minor)
everystate StashDropFocus.tla                                              # a suggested fix (by id: the next shown id at the drop still listed): passes
everystate -config FileText.cfg FileText.tla                              # the code (0.1.44: text_of, text_stale's `of.is_some()`, keep_line taken by the code view only), OwnFile Settles KeepsPlace KeepsLine: passes
everystate -config FileTextShows.cfg FileText.tla                         # 0.1.44 (KeyWakes FALSE), kept as a mutation: must exit 12 (Shows: a skeleton with nothing in flight)
everystate -config FileTextAsWritten.cfg FileText.tla                     # 0.1.43 (no text_of guard, Never signal), kept as a mutation: must exit 12 (OwnFile)
everystate -config FileTextAsWrittenKeyGuard.cfg FileText.tla             # the guard as first written (`k.is_some() && k != of`): must exit 12 (OwnFile)
everystate -config FileTextAsWrittenPlace.cfg FileText.tla                # 0.1.43, kept as a mutation: must exit 12 (KeepsPlace)
everystate -config FileTextNever.cfg FileText.tla                         # mutation (the code with text SignalEquals::Never): must exit 12 (KeepsPlace)
everystate -config FileTextTakeAny.cfg FileText.tla                       # mutation (every build of the body takes keep_line): must exit 12 (KeepsLine)
everystate -config FileTextNoGen.cfg FileText.tla                         # mutation (a read lands whatever its number): must exit 12 (Settles)
everystate -config DiffFull.cfg DiffFull.tla                              # the code (0.1.43: Full's whole-file args in still_asked): passes
everystate -config DiffFullNoRefresh.cfg DiffFull.tla                     # the code, no refresh: passes ShapeSettles and Settles
everystate -config DiffFullSourceOnly.cfg DiffFull.tla                    # mutation (still_asked by source only): must exit 12 (ShapeSettles)
everystate -config DiffFullSettles.cfg DiffFull.tla                       # the code, refreshes: must exit 12 (Settles; open finding, from before 0.1.43)
everystate -config TagDelete.cfg TagDelete.tla                           # suggested fix (local compare-and-delete first, remote delete with a lease): passes
everystate -config TagDeleteAsWritten.cfg TagDelete.tla                   # 0.1.46 delete_tag (remote first, then local): must exit 12 (HonestError; open finding)
everystate -config TagDeleteAsWrittenOther.cfg TagDelete.tla              # 0.1.46 delete_tag, a remote with another tag of the name: must exit 12 (RemoteOnlyItsOwn; open finding)
everystate -config TagDeleteNoLease.cfg TagDelete.tla                     # mutation of the fix (no lease): must exit 12 (RemoteOnlyItsOwn)
everystate -config RemoteTagsCache.cfg RemoteTagsCache.tla                # suggested fix (note_remote_tag bumps a number, an older read lands nothing): passes
everystate -config RemoteTagsCacheAsWritten.cfg RemoteTagsCache.tla       # 0.1.46 read_remote_tags replaces by_remote whole: must exit 12 (CacheTrueAfterOwn; open finding)
everystate -config TagUndo.cfg TagUndo.tla                                # 0.1.46 tag undo step (compare-and-swap update-ref, forget drops only the tag step): passes
everystate -config TagUndoNoCas.cfg TagUndo.tla                           # mutation (update-ref without the old value): must exit 12 (NoClobber)
everystate -config TagUndoForgetAll.cfg TagUndo.tla                       # mutation (a refused tag step clears its side): must exit 12 (HeadStepKept)
everystate -config SidebarFolders.cfg SidebarFolders.tla                  # the code (0.1.52: an effect per query clears only its lists' query_closed): passes
everystate -config SidebarFoldersAsWritten.cfg SidebarFolders.tla         # 0.1.51 (one effect on filter and worktree_filter empties all of query_closed): must exit 12 (FoldersRight; resolved in 0.1.52)
everystate -config SidebarFoldersNoClear.cfg SidebarFolders.tla           # mutation (no follow_query): must exit 12 (FoldersRight)
everystate -config SidebarFoldersSetIgnoresQuery.cfg SidebarFolders.tla   # mutation (set_folder always writes folders): must exit 12 (FoldersRight)
everystate SidebarTreeDeleteFocus.tla                                     # a suggested fix (the next row of the tree as shown at the delete): passes
everystate -config SidebarTreeDeleteFocusAsWritten.cfg SidebarTreeDeleteFocus.tla   # round 1 (LocalAt / TagAt walk git's order from `at`): must exit 12 (NextRow)
everystate SidebarShownKeys.tla                                           # the code (0.1.51 round 3: only LOCAL and TAGS note their keys; REMOTE does not write `shown_local`): passes
everystate -config SidebarShownKeysAsWritten.cfg SidebarShownKeys.tla     # round 2 (REMOTE's `ref_rows` called note_shown_keys(false, ..)): must exit 12 (NextRow)
everystate BranchLeadPin.tla                                              # a suggested fix (checkout clears the pin as it starts; a gone pin is let go only outside an operation by a read started after it was set): passes
everystate -config BranchLeadPinHeadTopic.cfg BranchLeadPin.tla           # the same fix, HEAD on topic (the branch renamed): passes
everystate -config BranchLeadPinAsWritten.cfg BranchLeadPin.tla           # the code (0.1.55, settle_pin on every applied read): must exit 12 (LeadsChosen, open finding)
everystate -config BranchLeadPinAsWrittenRename.cfg BranchLeadPin.tla     # the code, renames only, no press while busy: must exit 12 (LeadsChosen, open finding: a read in flight drops the renamed pin)
everystate -config BranchLeadPinAsWrittenHeadRename.cfg BranchLeadPin.tla # the code, renaming HEAD's own branch: must exit 12 (LeadsChosen, open finding: the head's name changed, the pin on main goes)
everystate -config BranchLeadPinAsWrittenCheckout.cfg BranchLeadPin.tla   # the code, checkouts only, no press while busy: must exit 12 (LeadsChosen, minor: HEAD's row pressed before the checkout's read lands)
everystate -config BranchLeadPinCodePress.cfg BranchLeadPinCode.tla        # round 2 code (pin_at, head_renamed, checkout clears), press pins HEAD's row too: must exit 12 (LeadsChosen, open: a read landing mid-rename of HEAD's branch)
everystate -config BranchLeadPinCode.cfg BranchLeadPinCode.tla             # round 2 code as is (HEAD's row pins None): must exit 12 (LeadsChosen, minor: HEAD's row pressed before the checkout's read)
everystate -config BranchLeadPinCodeRaceFixPress.cfg BranchLeadPinCode.tla # round 3's race fix with HEAD's row pinned (round 4's press; the baseline rule itself is checked in BranchLeadPinExternal): passes
everystate -config BranchLeadPinCodeRaceFixPressMain.cfg BranchLeadPinCode.tla # the same, HEAD on main: passes
everystate -config BranchLeadPinCodeRaceFixPressBusy.cfg BranchLeadPinCode.tla # the same, presses while busy: passes
everystate -config BranchLeadPinCodeRaceFix.cfg BranchLeadPinCode.tla      # round 3 code (baseline HEAD name, stamp at every end), HEAD's row pins None: must exit 12 (LeadsChosen, the minor press finding only, resolved in round 4)
everystate -config BranchLeadPinExternalCode.cfg BranchLeadPinExternal.tla  # the code (0.1.55 round 4: HEAD-name baseline apart from the pin, HEAD's row pins too), checkouts in a terminal, no operation started while their read is in flight (ExtSettles): passes
everystate -config BranchLeadPinExternalNoOutside.cfg BranchLeadPinExternal.tla # the code, failed operations, no outside checkout: passes
everystate -config BranchLeadPinExternalBaseFix.cfg BranchLeadPinExternal.tla # the code with the residual race in: must exit 12 at depth 7 (LeadsChosen, open minor: an operation starts while the watcher's read of an outside checkout is in flight)
everystate -config BranchLeadPinExternalRound3.cfg BranchLeadPinExternal.tla # round 3 (a press forgets the baseline): must exit 12 at depth 4 (LeadsChosen, resolved finding)
everystate BandEase.tla                                                   # the fix, now the code (round 2 row_band: 0 only in a style run where `at` changed and `laid` moved): passes
everystate -config BandEaseAsWritten.cfg BandEase.tla                     # the code (0.1.55 row_band duration: `seen` vs `laid` in any style run): must exit 12 (EaseRule, open finding)
everystate -config StickyFocusEnter.cfg StickyFocus.tla                    # the code (0.1.57): ↩ in the history focuses the first file row with row.focus(), no Stuck task: must exit 12 (NotUnder, open finding)
everystate -config StickyFocusEnterFix.cfg StickyFocus.tla                 # suggested fix (↩ goes through focus_row(0)): passes
everystate -config StickyFocusNoStuck.cfg StickyFocus.tla                  # mutation (0.1.55's focus_row under the sticky header): must exit 12 (NotUnder)
everystate -config StickyFocusAtomic.cfg StickyFocus.tla                   # the code, 400 pt, a task's answer and scroll as one step: passes
everystate -config StickyFocus.cfg StickyFocus.tla                         # the code, 400 pt, a key between a task's answer and its scroll: must exit 12 (NotUnder, open minor: stale task)
everystate -config StickyFocusAtomicShort.cfg StickyFocus.tla              # the code, 140 pt, atomic tasks: must exit 12 (Shown_, open minor: stale task)
everystate -config StickyFocusShort.cfg StickyFocus.tla                    # the code, 140 pt: must exit 12 (Shown_)
everystate -config StickyFocusGuardShort.cfg StickyFocus.tla               # guard only (task acts only for the focused row), 140 pt: must exit 12 (NotUnder, measured mid-reveal)
everystate -config StickyFocusGuardAtomicShort.cfg StickyFocus.tla         # guard only, atomic tasks, 140 pt: must exit 12 (NotUnder)
everystate -config StickyFocusInPlace.cfg StickyFocus.tla                  # suggested fix (guard + focus_in_place, the task reveals both ways), 140 pt: passes
everystate -config StickyFocusInPlaceFree.cfg StickyFocus.tla              # the same fix, tasks in any order: passes
everystate -config StickyFocusInPlaceAtomic.cfg StickyFocus.tla            # the same fix, 400 pt, atomic tasks: passes
everystate -config StickyFocusInPlaceTall.cfg StickyFocus.tla              # the same fix, 400 pt, 5 presses, any order: passes
everystate -config HistoryVimSeq.cfg HistoryVimSeq.tla                 # round 1 code (only bound keys between cancel), SeqBound: passes
everystate -config HistoryVimSeqAsWritten.cfg HistoryVimSeq.tla          # round 1 code, any key between cancels: must exit 12 (SeqExact; the round 1 finding)
everystate -config HistoryVimSeqCharFix.cfg HistoryVimSeq.tla            # round 2 code (an unbound printable key clears PENDING), keys handled one at a time: passes
everystate -config HistoryVimSeqNoCount.cfg HistoryVimSeq.tla            # mutation (the timer clears PENDING without the PRESSES check): must exit 12 (SeqBound)
everystate -config HistoryVimSeqTable.cfg HistoryVimSeqTable.tla       # round 2 code, the app (main thread matches the next key before the armed on_key_char is mounted): must exit 12 (SeqExact; open minor)
everystate -config HistoryVimSeqTableAtomic.cfg HistoryVimSeqTable.tla # round 2 code, one key at a time (the headless test): passes
everystate -config HistoryVimSeqTableAlways.cfg HistoryVimSeqTable.tla # suggested fix (the typed binding mounted whenever the chord is): passes
```

Exit 0 is a pass at the `.cfg`'s bounds; 12 is an invariant violation, 13 a
liveness violation, 11 a deadlock (TLC's codes). `-json` prints one JSON
object with the trace on the last line.

Every model names, per action, the function it stands for, and keeps a
configuration that must fail (a mutation of the code), so a pass is known to
mean something.

| Model | Code | Promise | Last checked |
|---|---|---|---|
| `RailSlide` | `store::slide` (`begin` / `done` / `none` / `ended`, the safety `set_timeout`), `Store::shown` -> `refresh_focusing_held` (`src/store.rs`); `selection()`'s aim effect and end task (`src/shell/rail.rs`); `Workspace::show` / `close` / `slides` (`src/workspace.rs`); `window()`'s pane deferral (`src/shell/mod.rs`); docs/design/rail-first-show.md §7.2 | while the fill slides to a pressed tab, a tab's first read does not land and its pane is not made (NoStall); once presses stop, every started read lands and every deferred pane is made (Settles) | 2026-12-16, 0.1.18 rail first show (uncommitted on `24f8aa0`), MaxPress = 3, MaxOther = 2, MaxZoom = 1: `RailSlide.cfg` (the code) passes (44,622 distinct states; also at MaxPress = 4, MaxOther = 3); `RailSlideNoCancel.cfg` exits 12 (the launch aim, replaced by the first press, would call `done(0)` and end that press's slide: safe only because nsh cancels an effect's tasks when it runs again), `RailSlideNoHold.cfg` exits 12, `RailSlideNoSafety.cfg` and `RailSlideRemount.cfg` exit 13, `RailSlideRemountRoot.cfg` passes. Checked in a scratch copy (headless, probe lines): a close of the tab above the shown one, then a press 50 ms later, still holds the read to 250 ms; closing the shown first tab aims `0 -> 0`, which ends after BASE, so the next tab's pane waits a slide with no visible slide. 2026-12-17, 0.1.20: rerun, all six exit as before; still stale on the pane (header), and `show` now also installs the shown repository's tokens in the pane's commit (modelled in `RepoAccent`, not here; whether that commit stalls the slide is A17, unmeasured). Left out: time (the safety timeout is assumed to fire after any slide in flight), reduced motion (the code calls `none` and nothing is held), a not-first read landing mid-slide (not held), the visible pane lagging `active` |
| `InsightsLines` | `Store::follow_insights` / `read_insights` / `start_lines` / `retry_lines` / `retry_insights` / `close_insights`, `tick_lines`, `Insights.lines_done` / `lines_run` (`src/store/insights.rs`); the Most changed Try again (`src/shell/insights.rs`); `lines::read_into`, `git::git_stream` (stop) | the lines shown (bars, contributors' lines, Most changed, the line figures) are those of the statistics shown; `lines_done` under a key holds that key's lines; with the page open and no read under way, Counting ends | 2026-12-15, rigor review of Insights 2 (uncommitted on `ea8b998`, 0.1.7), `Keys = {1, 2}`, `MaxGen = 8`, git failing either pass: `InsightsLines.cfg` (`RetryShownKey = TRUE`, a suggested fix) passes (25,150 distinct states, with `LinesSettle`); `InsightsLinesAsWritten.cfg` (the code) exits 12 on `DoneTrue`; rerun in re-review round 2 with the same results: `RetryShownKey = TRUE` is now the code (`retry_lines` uses `shown_key`, set with `stats` in one batch, `None` on Loading/Failed), and `LinesState::Counting` no longer carries the percent (still left out); `InsightsLinesNoGuard.cfg` exits 12 on `LinesOfShown`; `InsightsLinesKeepAsked.cfg` exits 13 on `LinesSettle`. The effect is taken to run in the same step as the chooser or refresh that changes the key; the 250 ms progress and the percent are left out (`tick_lines` only sets `Counting` under its own newest generation); a stopped pass's parsed records stay cached and are complete (`Records::feed` returns a record only once the next separator has arrived) |
| `InsightsRefs` | `insights::tip` (the Key), `read_insights`' cache, `stats::read` -> `read_refs` (`git for-each-ref`, after `git log`), `branches_and_tags` (`src/store/insights.rs`, `src/stats.rs`, `src/shell/insights.rs`); the watcher's refresh as one step | once the snapshot has caught up with the disk and no read is under way, Branches and tags (Local, Remote, Tags, Stale, latest tag, recent branches) are the repository's refs now, whatever the range | 2026-12-15, rigor review of Insights 2, `MaxHead = 2`, a tag toggled and a branch renamed any number of times: `InsightsRefs.cfg` (`Mode = "Snapshot"`, a suggested fix) passes (588 distinct states); the code exits 12 on `RefsNow` in all three configs: `InsightsRefsAsWritten.cfg` (Current: tag at HEAD, refresh, key unchanged), `InsightsRefsAsWrittenAll.cfg` (All: rename keeps every target), `InsightsRefsAsWrittenRace.cfg` (for-each-ref reads a tag made after the key's snapshot; the tag is deleted; the cached Stats keep it); `InsightsRefsKeyRefs.cfg` (the Key with the snapshot's refs, no race) passes at `MaxGen = 5` (24.6M states at 7), `InsightsRefsKeyRefsRace.cfg` exits 12. Rerun in re-review round 2 with the same results: `Mode = "Snapshot"` is now the code (`Insights.refs` rebuilt from `store.snapshot` by an effect; `read_refs` removed from `stats::read`); the tips read it adds is `InsightsTips`. Range, failures and the commit pass's own staleness (`git log HEAD` at read time, pre-existing) are left out |
| `InsightsTips` | `Store::follow_insights`' refs effect and `update_refs`, `Insights.tips` / `tips_busy` (`src/store/insights.rs`); `stats::read_tips` (`git for-each-ref refs/heads refs/tags`), `missing_tips`, `refs_of` (`src/stats.rs`) | once the snapshot has caught up with the disk and no tip read is under way, every local branch has its row (it is not one of `Refs::unread`) and a tag's date is known (no "Reading tags…" for good) | 2026-12-15, rigor re-review round 2 of Insights 2, one branch, `Shas = {1, 2}`, `MaxMoves = 3`: `InsightsTips.cfg` (`ByRef = FALSE`, read the asked shas, a suggested fix) passes (also at `Shas = {1, 2, 3}`, `MaxMoves = 5`); `InsightsTipsAsWritten.cfg` (the code) exits 12 on `RowsNow`. git failures are left out (the code files every asked sha `None` on any error too, see the finding); tags and remote branches (counted only) are left out; one branch stands for each |
| `SidebarFocusWalk` | `Walk::focus_key`, `focus_when_made` (16 ms `set_timeout`, `MAX_HOPS`, then the header), `FOCUS_ASKED`, `Walk::go`, `Walk::tabs_into`, `with_menu`'s Tab, `local_rows`' `RowFocus` effect through `after_answer` (`src/shell/sidebar.rs`); `HeaderTabs` (`src/ui/controls.rs`); nsh's list keeping the focused row's cell (`core/list.rs` `kept`) | a focus move asked earlier never lands after the keyboard has moved since (a newer request, a click elsewhere) (`NoSteal`) | 2026-12-15, perf pass 0.1.8 (uncommitted on `f83c8bd`), N = 4 rows, W = 2 made, MaxTries = 2, MaxActs = 4: `SidebarFocusWalkAsWritten.cfg` (the code) exits 12 on `NoSteal` in 5 states; `SidebarFocusWalk.cfg` (`Guarded = TRUE`, the code: the request moves the keyboard to the header, a newer request or the header losing it ends the wait) passes (366 distinct states; fix round 3). The window is a range of W rows; a wheel scroll moves it anywhere; scroll_to_index's layout centres it on the pin. Row ids are fixed: a refresh or filter that takes the chain's key off the list is the `MaxTries` exhaustion (focus to the header), which the model includes. Timer owners being disposed (a chain started by a row whose cell content goes stops silently), the sticky LOCAL row and Shift+Tab across sections' ends are left out |
| `SidebarKeyRefs` | `KeyRefs::bound_at` / `put` / `take` (`src/shell/mod.rs`) as `ref_rows` and `local_rows` use it on `virtual_list` cells (`src/shell/sidebar.rs`) | once every cell's effect has run, `refs.get(key)` is the cell that shows that key, and every key held names a cell showing it (`RefsRight`) | 2026-12-15, perf pass 0.1.8 (uncommitted on `f83c8bd`), keys x y z, a blank cell past the end: `SidebarKeyRefs.cfg` (the code) passes with 2 cells, MaxMade = 6 (19,594 distinct states) and with 3 cells, MaxMade = 5 (721,722); `SidebarKeyRefsNoMade.cfg` (`ByMade = FALSE`) exits 12 on `RefsRight` (c1 shows x, c1 rebinds to y, c2 is made for x, c2's effect puts x, c1's effect takes x: x has no row). Only settled states are asked: the callers (key handlers, `after_answer`, timers) run after the turn's effects. One item in two cells (nsh's list forbids it) is left out |
| `GraphInkBranch` | `graph::inks` in Branch mode (`Lanes.strands`, `best`, `named`, the `state.live(lane)` continue, the rank-guarded rename, the fork-out naming through `by_id` / `merge_branch`), over the rows of `graph::layout_kinds` (`src/graph.rs`); docs/design/graph-colors.md 2.3 | under Graph colors › Branch, every commit of the trunk is `lane-0` and no other branch is | 2026-12-15, Graph colors (uncommitted on `e6e257d`), Lanes = 3, Trunk + 2 features: `GraphInkBranch.cfg` (a fix) passes (3,718 distinct states; also at Lanes = 4: 48,334); `GraphInkBranchAsWritten.cfg` (the code) exits 12 on `TrunkIsLaneZero`, and so do `GraphInkBranchJoin.cfg` and `GraphInkBranchSubject.cfg` (each path alone) and `GraphInkBranchRenameAlways.cfg` (mutation). Re-review round 2: the code now takes the best-ranking strand at a branch point (JoinBest = TRUE) but still ranks a subject-named trunk 2 (TrunkByName = FALSE), so it matches `GraphInkBranchSubject.cfg`, which still exits 12; `GraphInkBranch.cfg` passes, `GraphInkBranchJoin.cfg` and `GraphInkBranchAsWritten.cfg` (the old join rule) still exit 12, `GraphInkBranchRenameAlways.cfg` exits 12. One row is one step (the pass is sequential); left out: stashes (NEUTRAL, rank 3, never ranks above a branch), WIP rows (skipped), hue collisions, Author mode, paging (`by_id` sees only loaded rows) |
| `WorktreePass` | `Store::worktree_pass` (`Marks.wip_pass`: `again`, `asked`, `took`), its call in `refresh_focusing` on an applied read with `origin == Origin::Refresh`, `Store::refresh` / `Store::reread`, `follow_worktrees`; `git::worktree_candidates`, `listed_worktrees`, `read_worktree_wips` (`src/store.rs`, `src/git.rs`); docs/design/worktree-wip.md 2.6 | a status pass over the other worktrees starts within 30 s of the last, for the same worktrees and HEADs, only when the user pressed Refresh (the cost bound); once nothing is loading, a worktree's row hangs on the commit the worktree is on | 2026-12-14, worktree WIP rows (uncommitted on `6eaca9a`), one dirty worktree, MaxHead = 3, MaxT = 4, Window = 2: `WorktreePass.cfg` (a fix) passes (4,905 distinct states; also at MaxHead = 4, MaxT = 6: 21,854); `WorktreePassAsWritten.cfg` (the code) exits 12 on `Throttled`, `WorktreePassAsWrittenStale.cfg` (the code) on `OnHead`, `WorktreePassNoKeyAgain.cfg` (the fix without the rerun on a changed key) on `OnHead`; re-review round 2: the code now matches `WorktreePass.cfg` (ForceOps = FALSE, AgainOnKey = TRUE, RerunForced = FALSE; `Window` stands for max(30 s, 10 x the last pass)), which passes (exit 0); the three others still exit 12. Reads are one at a time (their order is `StoreRefresh`'s); the setting, closed tabs, timeouts, the changed count and W leaving the candidates (see `WorktreePassGone`) are left out |
| `WorktreePassGone` | `Store::worktree_pass`, its `candidates.is_empty()` branch, the pass's landing (`wips.set(found)`) (`src/store.rs`); `git::listed_worktrees` | once nothing is loading, a worktree has a row only while it is a listed candidate (and then on its HEAD) | 2026-12-14, re-review round 2 of worktree WIP rows, MaxHead = 2: `WorktreePassGone.cfg` (a fix: the empty branch sets `again` while a pass runs) passes (72 distinct states); `WorktreePassGoneAsWritten.cfg` (the code) exits 12 on `OnList`. Re-review round 3: the code now matches `WorktreePassGone.cfg` (exit 0); `WorktreePassGoneAsWritten.cfg` still exits 12. No throttle (that is `WorktreePass`'s); one other worktree; W never comes back (see `WorktreePassReturn`) |
| `WorktreePassReturn` | as `WorktreePassGone`, plus the round-3 `p.key = Vec::new()` while running, and `git::read`'s `worktrees.unwrap_or_default()` | as `WorktreePassGone`, with W listed again at the same HEAD after a read that listed no candidate | 2026-12-14, re-review round 3, MaxHead = 2: `WorktreePassReturn.cfg` (a fix: the empty branch always forgets the key) passes (245 distinct states); `WorktreePassReturnAsWritten.cfg` (the code) exits 12 on `OnList`. Round 4: the code now matches `WorktreePassReturn.cfg` (EmptyKeyAlways = TRUE; the empty branch clears `key` and `started` whether or not a pass runs), which passes; `WorktreePassReturnAsWritten.cfg` still exits 12. Round 5: rerun, same results (exit 0 / 12); its `FinishPass` sets `wipHead` even for a pass whose key was forgotten, which the code no longer does (R3): that landing is modelled in `WorktreePassLand`. The 30 s throttle is abstracted as "an unchanged key starts no pass" (true for 30 s, and later only if some read applies) |
| `WorktreePassLand` | `Store::worktree_pass`, `WipPass::forget`, `WipPass::land` and the pass's task (`if !stale && ...`, the follow-up `worktree_pass(asked)`) (`src/store.rs`); `git::listed_worktrees` | as `WorktreePassReturn` (`OnList`), for two worktrees, with Refresh forcing; and R3 (`NoStaleRows`): a pass whose candidates the empty branch forgot while it ran never sets `wips` | 2026-12-14, review round 5 of worktree WIP rows (uncommitted on `15b2e11`), W = {w1, w2}, MaxHead = 2: `WorktreePassLand.cfg` (the code) passes (189,988 distinct states); `WorktreePassLandBefore.cfg` (no stale skip) exits 12 on `NoStaleRows`; `WorktreePassLandKeyWhileRunning.cfg` (mutation: `p.key = key` while running, which hides the staleness and drops the rerun) exits 12 on `OnList`. A worktree is unlisted with its folder kept (status reads), or removed for good (status may fail); the 30 s throttle is abstracted as in `WorktreePassReturn`; the setting, timeouts and the count are left out. A first run that let a removed worktree come back at the same path and HEAD failed `OnList` (a status that failed while it was gone leaves no row, and the unchanged key starts no pass): left out as unrealistic, the same holds for any status that fails once (up to 30 s and the next applied read) |
| `WorktreeReadLimit` | `git::read_worktree_wips_timed`, `read_worktree_wips_with` (`WipRead::read`), `status_limit`; `WipPass.read`, `WipPass::land` (`src/git.rs`, `src/store.rs`) | R2: a worktree some pass read to the end (clean or not) never gets the 20 s first-read limit again; one never read to the end always does | 2026-12-14, review round 5, P = {a, b}: `WorktreeReadLimitAsWritten.cfg` (the code: `WipRead::read` keeps only this pass's candidates) exits 12 on `FirstOnly`; `WorktreeReadLimit.cfg` (a fix: keep earlier paths, prune to the worktree list) passes (34 distinct states). One pass at a time (`WipPass.running`), so the clone at start and the store at landing never race |
| `WorktreeKeyStep` | `Store::step_selection` -> `wait_for_page` (`Marks.pending`), `follow_pages` (`len > at`), `skip_worktree_rows`, a status pass landing (`worktree_pass`) (`src/store.rs`) | Down on the last loaded commit with more to come ends on the commit after it once the step is applied: a press is never used up without a move | 2026-12-14, worktree WIP rows (uncommitted on `6eaca9a`), MaxC = 3: `WorktreeKeyStep.cfg` (a fix: applied once a commit follows the anchor) passes (14 distinct states; 26 at MaxC = 5); `WorktreeKeyStepAsWritten.cfg` (the code) exits 12 on `StepMoves`. One worktree row, one commit a page; searches are `HistoryKeyStep`'s |
| `StoreRefresh` | `Store::refresh`, `Store::run`, `Loads` (`src/store.rs`) | with no load in flight, the window shows the repository as it is on disk; `loading` is true exactly while a load is in flight (the toolbar's Refresh glyph shows it: see `BusyGlyph`) | 2026-12-01, on `db03a20` plus the generation fix: `StoreRefresh.cfg` passes (1666 states), `StoreRefreshUnguarded.cfg` fails (exit 12), rerun after the owner fix; rerun in the redesign review: same results (the apply branch now also sets `loaded` and `wave`, which the model leaves out) |
| `StoreRefreshCancel` | `Store::refresh`, `Loads`, the toolbar's Refresh (`src/shell/toolbar.rs`), tab switch (`src/shell/mod.rs`) | `loading` is true exactly while a load task is alive, and goes off when the last one finishes | 2026-12-01, on `db03a20` plus the generation and owner fixes: `StoreRefreshCancel.cfg` (the code) passes (9253 states); the mutations `StoreRefreshCancelAsWritten.cfg` exit 12, `StoreRefreshCancelStuck.cfg` exit 13; rerun in the redesign review: same results |
| `StoreRefreshError` | `Store::refresh`, `Loads`, `load_error`, `Store::dismiss_error` (`src/store.rs`), the error bar's Dismiss (`src/shell/mod.rs`) | with no load in flight, the error line shows exactly when the newest-started load failed, and otherwise the window shows disk | 2026-12-01, on `db03a20` plus the generation and owner fixes: `StoreRefreshError.cfg` passes at `MaxChanges = 2` (5043 states; 61735 at 3); `StoreRefreshErrorUnguarded.cfg` (the code before the generation fix) exits 12: an older load's failure finishing last overwrote a newer success.; rechecked after Dismiss was made to refresh (`Gens` bumped by one): `StoreRefreshError.cfg` (`DismissRefreshes = TRUE`, the code) passes at `MaxChanges = 2` (41311 states), `StoreRefreshErrorUnguarded.cfg` still exits 12, and `StoreRefreshErrorDismissStale.cfg` (`DismissRefreshes = FALSE`, the code before) exits 12; in the rigor review of the Dismiss change, `NoSilentStale` (nothing in flight and no error line => the window shows disk, Dismiss's promise said directly) was added to all three configs: `StoreRefreshError.cfg` passes (41311 states; 571944 at `MaxChanges = 3`), `StoreRefreshErrorDismissStale.cfg` exits 12 (trace: a refresh after a change fails, Dismiss, the window shows the old repository with no error and nothing in flight), `StoreRefreshErrorUnguarded.cfg` exits 12; rerun in the redesign review: same results (Dismiss unchanged; the history's "Try again" also calls `dismiss_error`) |
| `BusyGlyph` | `ui::controls::busy_icon_button` (`src/ui/controls.rs`): the spin, its effect, the settle tasks | while its predicate holds the glyph turns (the toolbar's Refresh binds it to `Store.refreshing`, a non-watcher load in flight, since everyday git part 1; `loading` before) (under reduced motion it never does), and once `loading` is false and the settle tasks are done nothing animates it | 2026-12-01, rigor review of the indicator change: `BusyGlyph.cfg` (motion, 3 settle tasks) passes (106 states; 349 at 4 tasks), `BusyGlyphReduced.cfg` passes (54), `BusyGlyphUnchecked.cfg` (settle's timing started without `!busy()`) exits 12 on `TurnsWhileBusy`. Untimed: the "settles within `motion::BASE`" is not checked. Assumes the effect reruns in the commit that flips `loading`, before any task resumes; reduced motion is constant; rerun in the redesign review: `busy_icon_button` unchanged, same results |
| `PromptClose` | `PromptMotion::close`, the card's `confirm`, Cancel, Escape via `Store::step_back` (`src/shell/prompt.rs`, `src/shell/mod.rs`), `Store::run`'s busy guard, tab switch | a dialog the user confirmed or cancelled goes and stays gone; one opening acts once | 2026-12-01, rigor review of the redesign (uncommitted on `c876815`): `PromptCloseAsWritten.cfg` (`Fixed = FALSE`, the code) exits 12 on `DismissedGoes`; `PromptCloseAsWrittenTwice.cfg` (the code) exits 12 on `ActsOnce`; `PromptClose.cfg` (`Fixed = TRUE`, a `closing` flag and the task under `Store.owner`: a suggested fix, not the code) passes (56 states) at `MaxTasks = 3`, `MaxAsks = 3`. **Superseded by `PromptDismiss`**: the code no longer matches either variant (the prompt now leaves the store at once); `PromptCloseAsWritten*.cfg` model the code before the fix, and all three were rerun with the same results |
| `PromptDismiss` | `PromptMotion::close` (returns false once the prompt is gone), the card's `confirm`, Cancel, the scrim, Escape via `Store::step_back`, `prompt_layer`'s effect and `shown`, `Store::ask` / `close_prompt`, `Store::run`'s busy guard, tab switch (`src/shell/prompt.rs`, `src/shell/mod.rs`, `src/store.rs`) | a dialog the user confirmed or cancelled leaves the store at once and its card goes once its exit has played; one opening makes git act at most once; the open dialog is the card on screen | 2026-12-01, review of the dialog fix (uncommitted on `c876815`): `PromptDismiss.cfg` (the code) passes (849 states) at `MaxAsks = 3`, `MaxTasks = 4`; 4397 states at 4 / 6; `PromptDismissNoGuard.cfg` (close does not return false for a gone dialog) exits 12 on `ActsOnce`; `PromptDismissClearAlways.cfg` (the exit clears `shown` without looking at the store) exits 12 on `OpenShown`. Effects may run late (any action may come between a write and the effect); a superseded exit may resolve early or never |
| `DiffClose` | `DiffMotion::close`, `diff_pane`'s entrance, `Store::open_diff` / `close_diff` (`src/shell/diff.rs`, `src/store.rs`), tab switch | once no exit plays, the middle pane shows the diff the user last asked for, and an open diff's pane is visible | 2026-12-01, rigor review of the redesign: `DiffCloseAsWritten.cfg` (`Fixed = FALSE`, the code) exits 12 on `ShowsAsked`; `DiffCloseAsWrittenFaded.cfg` (the code) exits 12 on `VisibleWhenOpen`; `DiffClose.cfg` (`Fixed = TRUE`, a suggested fix) passes (142 states) with 2 sources and 3 close tasks. Untimed: an exit is taken to land at its end when it starts. **Superseded by `DiffReopen`**: the code now has `diff_opens` and `closing`; `DiffCloseAsWritten*.cfg` model the code before the fix; rerun, same results |
| `DiffReopen` | `DiffMotion::close` / `enter` / `finish`, `diff_pane`'s effect on `diff_opens`, `Store::open_diff` / `close_diff` / `select`, repository()'s `cleanup`, Escape and the Back button's owners (`src/shell/diff.rs`, `src/shell/mod.rs`, `src/store.rs`) | once no exit plays, the middle pane shows the diff the user last asked for, an open diff's pane can be seen, and Escape / Back on an open diff is not ignored | 2026-12-01, review of the diff fix: `DiffReopen.cfg` (the code) passes (775 states) with 2 sources, `MaxOpens = 4`, 3 close tasks; 9482 states at 3 / 6 / 4; mutations exit 12: `DiffReopenNoReplay.cfg` (entrance only on mount) on `VisibleWhenOpen`, `DiffReopenNoBumpSame.cfg` (no count for the diff already open) on `ShowsAsked`, `DiffReopenNoFinish.cfg` (no cleanup on a tab switch) on `ShowsAsked`. Assumes effects run before the next input event (a task may resume first); untimed |
| `CommitLanding` | `Store::commit`'s `newest`, `Store.landing`, `Store::landed`, `commit_row`'s effect (`src/shell/history.rs`), `Store::refresh` | the drop-in plays only for a commit the user's Commit made | 2026-12-01, rigor review of the redesign: `CommitLandingAsWritten.cfg` (`Exact = FALSE`, the code) exits 12 on `LandsOwn`; `CommitLanding.cfg` (`Exact = TRUE`, `landing` holds the id the op made: a suggested fix) passes (342658 states) at `MaxCommits = 3`, `MaxLoads = 4`; rerun in the review of the dialog and diff fixes: `Store::landed` unchanged (`before != id`), same results, **fixed after the run**: `Store::commit` now reads `HEAD` after the commit and `landing` holds that id; `landed` compares equal, so `CommitLanding.cfg` (`Exact = TRUE`) is the code and `CommitLandingAsWritten.cfg` the code before |
| `PromptInert` | the card's `leaving` (`accessibility_elements_hidden`, `pointer_events`, the fields' blur), its `confirm` and Cancel, `PromptMotion::close`, `prompt_layer`'s effect, `Store::ask` / `close_prompt` / `step_back` (`src/shell/prompt.rs`, `src/store.rs`, `src/shell/mod.rs`) | a dialog the user confirmed or cancelled can no longer be reached (screen reader, pointer, keyboard) while its exit plays; a press on a card acts for that card's dialog only; one opening acts at most once | 2026-12-01, review of the inert-card round (uncommitted on `c876815`): `PromptInert.cfg` (`Inert = "storeNone"`, the code; `Sync = TRUE`, an effect runs in the turn of its write, as nsh-core 0.6.1 does outside a `batch`) passes (279 states) at `MaxAsks = 3`, `MaxTasks = 4`; `PromptInertLate.cfg` (the code, `Sync = FALSE`) exits 12 on `LeavingInert`; `PromptInertMine.cfg` (`Inert = "notMine"`, a hardening) passes with effects late (524 states); `PromptInertNever.cfg` (the card never inert, the code before) exits 12 on `LeavingInert`. `PromptDismiss` rerun: same results (its actions still match). **Hardened after the run**: the card's `leaving` is now "the store's dialog is not mine" (`Rc::ptr_eq` on `on_confirm`), and Confirm and Cancel act only while it is mine, so `PromptInertMine.cfg` is the code |
| `UndoRun` | `Store::run_then` (the busy gate), `Store::run_recorded`, `Store::undo` / `redo` / `travel` (`src/store.rs`); `Position::read`, `Step::of` / `undo` / `redo` / `go`, `History::record` / `undone` / `redone` / `forget` (`src/undo.rs`) | a step recorded for an operation names exactly the move it made (unless HEAD was moved from outside during its blocking work); Undo and Redo move HEAD only from where the step left it; `busy` holds exactly while a task runs, one at a time | 2026-12-01, the safety batch (uncommitted on `d766067`): `UndoRun.cfg` (the code) passes (6350 states) at `MaxMoves = 4`, `MaxStarts = 5`; `UndoRunUngated.cfg` (run without the busy check) exits 12 on `OwnMove` (two operations' reads interleave: a step spans both moves); `UndoRunUnchecked.cfg` (`Step::go` without the HEAD check) exits 12 on `NoBlindMove` (an outside commit, then Undo resets over it). Git refusing (`Refused::Blocked`) is a nondeterministic choice; the outside may move HEAD at any step |
| `SelectionById` | `Store.selected` / `selected_row` / `selected_commit`, `Store::refresh`'s apply (the clear of a gone commit), `select` / `select_row` / `select_and_reveal` / `step_selection` (`src/store.rs`), the history rows, the details, a tab switch (`src/shell/mod.rs`, `src/workspace.rs`) | the details show the commit the user picked while the history has it, and nothing else; a selection always has a commit to show | 2026-12-01, the safety batch (uncommitted on `d766067`): `SelectionById.cfg` (the code) passes (27432 states) with 2 tabs, `MaxIds = 5`, `MaxLen = 3`; `SelectionByIdIndex.cfg` (`ByIndex = TRUE`, the code before) exits 12 on `SameCommit` (a commit on top, a refresh: the details move to another commit); `SelectionByIdNoClear.cfg` (`Clear = FALSE`) exits 12 on `NoBlankDetails`. Loads are applied atomically here (`StoreRefresh` covers their order); `StoreRefresh`'s apply now also clears the selection, which that model leaves out |
| `UndoGo` | `Step::go` (`src/undo.rs`): `Position::read`, then the `git reset` / `git checkout`; `Store::travel` (`src/store.rs`) | Undo and Redo move HEAD only from where the step left it | 2026-12-01, rigor review of the safety batch (uncommitted on `d766067`): `UndoGo.cfg` (`Atomic = FALSE`, the code) exits 12 on `NoBlindMove` at `MaxMoves = 3`, `MaxTravels = 2` (trace: Undo's check reads HEAD at the step's `after`, a terminal commits, the reset moves HEAD back over that commit); `UndoGoAtomic.cfg` (`Atomic = TRUE`, a compare-and-swap move: a suggested fix) passes (21 states). `UndoRun` models `Step::go` as one action, so its `NoBlindMove` holds only under that assumption |
| `SelectionDetail` | `Store::follow_selection` (the effect on `selected_commit`, its load task and the task's cancellation), `select`, `Store::refresh`'s apply (the clear of a gone selection, a ref put on the selected commit) (`src/store.rs`), the details (`src/shell/details.rs`) | while a commit is selected the details show it or a loading state, never another commit's; once no load is in flight they show the selected one's | 2026-12-01, rigor review of the safety batch: `SelectionDetail.cfg` (`Cancel = TRUE`, the code) passes with 3 commits, `MaxSteps = 5` (3760 states; 12008 at 7); `SelectionDetailNoCancel.cfg` (the load task not cancelled when the effect reruns) exits 12 on `DetailsMatch` (select a, select b, a's load lands). Assumes nsh-core 0.6.1 runs the effect as the batch ends (before any task resumes) and that its cleanups cancel the task; load errors are left out |
| `AutoFetch` | `auto_fetch`'s check (`src/shell/mod.rs`), `Store::background_fetch` / `mark_closed` / `fetch_since`, `Store::run_then`'s busy gate and `Remoting.queued` / `stop` (`src/store.rs`), `git::background_fetch` / `Stop` (`src/git.rs`), `Workspace::open` / `show` / `close` (`src/workspace.rs`), `settings::fetch_due` | a background fetch never overlaps a user operation on the same store; it starts only for the shown tab while it is open; `busy` holds exactly while a user operation runs or waits (released on every path); an operation waits only behind a running fetch, whose end starts it (or drops it on a closed tab); a fetch result is never applied to a closed tab | 2026-12-01, the review fixes of the Settings change (uncommitted on `96d7d9d`): the background fetch no longer holds `busy` (sets `background`); a user operation takes `busy`, is queued and stops the fetch (SIGTERM to its process group), and starts when the fetch's turn ends. `AutoFetch.cfg` (the code) passes (4097 distinct states) with 3 tabs; mutations exit 12: `AutoFetchUngated.cfg` (`Gated = FALSE`) on `NoOverlap`, `AutoFetchUnchecked.cfg` (`Recheck = FALSE`) on `StartsShownOpen`, `AutoFetchApplyClosed.cfg` (`DropClosed = FALSE`) on `NoApplyClosed`, `AutoFetchNoWait.cfg` (`Wait = FALSE`: start the operation at once, beside the stopping fetch) on `NoOverlap`. Stopping only ends the fetch sooner, so it is not a step: `Finish` may come at any time. Whether the interval has passed is a free choice (untimed; see `AutoFetchRetry`) |
| `SettingsSave` | `Prefs::update` (`saving` / `dirty`: one save at a time, a re-save of the values then, `note` from the last save) (`src/prefs.rs`), `Settings::save` (`settings.json.tmp`, then rename) (`src/settings.rs`) | once no save is in flight, settings.json holds what the user last chose or the page says the save failed; "Couldn't save settings" shows only when the file is not what is in memory | 2026-12-01, the review fixes of the Settings change (uncommitted on `96d7d9d`): at `MaxUpdates = 3`, `SettingsSave.cfg` (`Serial = TRUE`, the code) passes (91 distinct states); the code before (a task per change) exits 12: `SettingsSaveAsWritten.cfg` (with disk failures), `SettingsSaveAsWrittenNoDisk.cfg` on `HonestNote` (the first rename moves the newer values, the second finds no tmp file), `SettingsSaveAsWrittenLost.cfg` on `Persisted` (a lost update: settings.json says Light, memory Dark, no note). A write is one step (a torn write is left out, and would only add failures) |
| `AutoFetchRetry` | `auto_fetch`'s check (`src/shell/mod.rs`), `settings::fetch_due`, `Store::fetch_since` (the later of `last_fetch` and `last_attempt`) / `background_fetch` (`last_attempt` as it starts) (`src/store.rs`) | a background fetch starts at most once per chosen interval, so a failing remote is not asked on every 30 s check | 2026-12-01, the review fixes of the Settings change: `AutoFetchRetry.cfg` (`CountAttempts = TRUE`, the code) passes (92 distinct states) at `Every = 2`, `MaxTime = 6`; `AutoFetchRetryAsWritten.cfg` (the code before: `last_fetch` on success only) exits 12 on `RateKept`. Time in checks; fetch duration and failure free. tests/auto_fetch_retry.rs checks the same against a refusing local remote |
| `AutoFetchReopen` | `Workspace::close` -> `Store::mark_closed` (stops the background fetch), `Workspace::open` / `add` (a new `Store` for a folder whose closed tab still runs git) (`src/workspace.rs`, Settings' Remove in `src/shell/settings.rs`), `Store::background_fetch`, `run_then`, `start`, `RepoGate` (`src/store.rs`); `tests/auto_fetch_reopen.rs` | a background fetch of a repository never runs together with a user operation on that repository, nor with a second background fetch of it | 2026-12-01, rigor review of the Settings review fixes (uncommitted on `96d7d9d`): `AutoFetchReopenAsWritten.cfg` (`PerRepo = FALSE`, the code) exits 12 on `RepoNoOverlap` at 3 tabs of one folder (trace: tab 1's background fetch starts, the tab is closed or Removed in Settings, the folder is opened again as tab 2, a user op on tab 2 starts beside the old git fetch; or tab 1's Pull runs, the tab is closed, tab 2's background fetch starts beside it); `AutoFetchReopen.cfg` (`PerRepo = TRUE`, a suggested fix: a fetch-in-flight mark per repository path) passes (273 distinct states). Fixed in the same change: `RepoGate` per repository path, `mark_closed` stops the fetch, and `Finish` also drops the queued operations of the path's closed stores; rerun 2026-12-01: `AutoFetchReopen.cfg` (`PerRepo = TRUE`, now the code) exits 0 with 231 distinct states, `AutoFetchReopenAsWritten.cfg` (the code before, the must-fail mutation) exits 12. Worktrees of one repository (different paths, shared refs) are left out |
| `LazyTabs` | `Workspace::new` / `add` / `show` / `open` / `close`, `Store::shown` (`src/workspace.rs`, `src/store.rs`); `tests/lazy_tabs.rs` | a tab reopened at launch runs no git (nor gh) until it has been shown; the tab on screen has had its reads started (never stuck at its skeletons) | 2026-12-01, the performance batch (uncommitted on `83d5e90`): `LazyTabs.cfg` (the code) passes (136 distinct states) with 3 reopened tabs and one opened later; `LazyTabsEager.cfg` (`Lazy = FALSE`, the code before: `add` read every tab) exits 12 on `HiddenQuiet`; `LazyTabsCloseNoStart.cfg` (`CloseStarts = FALSE`: `close` shows the next tab without `Store::shown`) exits 12 on `ShownStarted` |
| `HistoryPage` | `Store::load_more`, `Loads.limit`, `Store::refresh` (the limit read as a load starts), `Loads`, `Snapshot::load_upto` / `Snapshot.more` (`src/store.rs`, `src/git.rs`), the history's `on_load_more` (`src/shell/history.rs`); `tests/history_pages.rs` | with no load in flight, the history shown was read with the limit asked for now: a page asked for is never lost to an older, shorter load, and a refresh never cuts the history back | 2026-12-01, the performance batch (uncommitted on `83d5e90`): `HistoryPage.cfg` (the code) passes (1255 distinct states) at `MaxRepo = 3` pages, `MaxLoads = 5`, the repository growing; `HistoryPageUnguarded.cfg` (`Guarded = FALSE`) exits 12 on `Settled` (the first page's load lands after the second's); `HistoryPageNoLoad.cfg` (`MoreLoads = FALSE`: the limit raised, the load left to the next refresh) exits 12 on `Settled` |
| `HistorySearch` | `Store::set_search_text` / `run_search` / `land` / `land_all` / `go_to` / `read_for` / `match_landed` / `land_seek` / `rerun_search` / `close_search`, `Search.run` (`src/store/search.rs`), `refresh_focusing`'s apply calling `rerun_search` and `match_landed`, `load_upto` (`src/store.rs`), `find::Hits` (`src/find.rs`); `tests/search.rs`, `tests/search_typing.rs` | only the newest query's matches are lit, never over a newer run's; a refresh or watcher read while the band is open keeps the matches lit and reruns the same search; a step to a match lands only if it is the newest step, of the query still lit, with the band open; a closed band lights nothing; superseded searches' git is stopped | 2026-12-23, 0.1.41 (search highlights, uncommitted on `a04f4dc`), `MaxGen = 5`, `MaxLoads = 2`: `HistorySearch.cfg` (the code) passes (5168688 distinct states); `HistorySearchNoGen.cfg` (`Guarded = FALSE`) exits 12 on `NoStaleLand`, `HistorySearchRefreshUnlights.cfg` (`RefreshKeeps = FALSE`) on `LitSurvivesRefresh`, `HistorySearchStaleSeek.cfg` (`SeekGuard = FALSE`) on `NoStaleSeek`, `HistorySearchNoKill.cfg` (`Kill = FALSE`) on `BoundedRunning`; each mutation config checks `TypeOK` and its own invariant. The old model's list replacement (`shown`, `filtered`) and paging (`AskPage`, `PageLand`) are gone: `lit` is the generation whose matches are lit, `open` the band open with a query, `Seek` / `SeekLand` the step to a match (its row read by `load_upto` when not loaded, folded into the step in flight), `Clear` Esc with text. `qv` / `litq` stand for the query's text, which a seek checks (`land_seek` compares text, so a rerun of the same query keeps a step waiting for its row). The history's read up to a far match is `HistoryPage`'s `load_more` under another limit, left to that model. Rigor review 2026-12-23: all five configs rerun with the same results (`HistorySearch.cfg` exits 0 with 5168688 distinct states in 125 s; the four mutations exit 12 on their own invariant). The model's `Finish` lights a run's whole list in one step, so it cannot see `land` (the first 200 ids) replacing a complete `Lit` before `land_all`: `LitSurvivesRefresh` holds here but the rerun still unlights the matches past the first 200 (`SearchSeek`, `LitNoShrink`). Nor does it model a selection by the user while a step waits (`SearchSeek`, `NoYank`) or `Search.loading` (`LoadingEnds`). |
| `SearchSeek` | `Store::go_to` / `read_for` / `match_landed` / `land_seek` / `land` / `land_all` / `drop_stale_target` / `rerun_search` / `close_search` (`src/store/search.rs`), `load_upto`, `refresh_focusing_held`'s apply (`rerun_search` and `match_landed` only for an applied, good read), `Loads::finish`, `select_row` (`src/store.rs`) | a step to a far match never lands over a selection the user made after it (`NoYank`); the band reads `Loading…` only while the read it waits for is under way (`LoadingEnds`); with the query and the repository unchanged, a rerun never lights only part of the matches in place of all of them (`LitNoShrink`) | 2026-12-23, rigor review of 0.1.41 (search highlights, uncommitted on `a04f4dc`), `MaxGen = 4`, `MaxQ = 2`, `MaxSteps = 2`, `MaxLoads = 3`, one far match: `SearchSeekAsWritten.cfg` (the code) exits 12; `SearchSeekAsWrittenYank.cfg` exits 12 on `NoYank` (a step to a far match, `load_upto`'s read in flight, the user presses another row, the read lands: `match_landed` selects and scrolls to the match); `SearchSeekAsWrittenFail.cfg` exits 12 on `LoadingEnds` (the read fails after `REVEAL_DELAY`: no `match_landed`, `Loading…` stays with nothing in flight); `SearchSeekAsWrittenDrop.cfg` exits 12 on `LoadingEnds` (a new query's ids land: `drop_stale_target` lets the step go but leaves `Search.loading`); `SearchSeekAsWrittenShrink.cfg` exits 12 on `LitNoShrink` (a read lands with the band open, `rerun_search`'s `land` replaces the whole list with its first 200 ids); `SearchSeek.cfg` (the four suggested fixes) passes (117976 distinct states). The near step (row listed) lands at once and is `HistorySearch`'s `Seek`; the glide, the index order and the far match's position are left out; one match stands for all |
| `HistoryKeyStep` | `Store::step_selection` / `select_end` -> `wait_for_page` (`Marks.pending`), `follow_pages`, `load_more`, `select` (`src/store.rs`); `search_page`, `run_search`, `land`, `close_search`, `rerun_search` (`src/store/search.rs`); `tests/history_keys.rs` | a key's step past the last loaded row moves the selection only in the list it was pressed in (`StepInOwnList`); a refresh or watcher read while results show never cuts them back to their first page (`ResultsNotCut`) | 2026-12-01, rigor review of finding things (uncommitted on `93bdb9b`), `MaxGen = 4`, `MaxPages = 3`: `HistoryKeyStepAsWritten.cfg` (`ListGuard = FALSE`, the code) exits 12 on `StepInOwnList` (↓ at the history's last loaded row, a query typed before the page lands, its results land, the list scrolled: the results' page lands and `follow_pages` selects results row `count`; or ↓ at the last result row, Escape Escape before the page lands: the history's row `count` is selected and revealed); `HistoryKeyStepRerunCut.cfg` (`RerunKeepsLen = FALSE`, the code) exits 12 on `ResultsNotCut` (results paged to 2 pages, a watcher read applies, `rerun_search`'s run lands its first page only); `HistoryKeyStep.cfg` (both fixed) passes (1133 distinct states). Lengths are counted in pages; the count's landing and errors are left out. Fixed in the review round (`KeyWait` keeps the list; `rerun_search` reads as many rows as shown): `HistoryKeyStep.cfg` is now the code and exits 0; `HistoryKeyStepAsWritten.cfg` and `HistoryKeyStepRerunCut.cfg` model the code before and exit 12. Rerun in the fix round's rigor review: same results (1133 distinct states; 12, 12). The code names a step's list by the query's value (`KeyWait.list == listed_list()`), the model by a fresh id per query typed: the same text typed again (or a rerun of a different generation) keeps the step, which then walks pages until its row; the model does not explore that, nor `follow_pages`' re-ask (liveness), nor a failed page leaving the step to apply on a much later read. 2026-12-16, rigor re-review of 0.1.17 round 2: `HistoryKeyStep.cfg` 0, `HistoryKeyStepRerunCut.cfg` 12 as before, but `HistoryKeyStep.cfg` no longer matches the code: `search_first` now clamps any `rows <= HISTORY_PAGE` to `FIRST_ROWS` (200), and `rerun_search` asks `shown.max(HISTORY_PAGE)`, so results shown at 201..2000 rows are re-read as 200 (open finding). For those lengths `HistoryKeyStepRerunCut.cfg` is the code. 2026-12-16, round 3: fixed (`search_first` reads `rows` as given, `rerun_search` asks `shown.max(FIRST_ROWS)`); `HistoryKeyStep.cfg` matches the code again and exits 0, `HistoryKeyStepRerunCut.cfg` exits 12 (page units: the model's first page of 1 stands for `FIRST_ROWS`, a rerun reads every shown row) 2026-12-23, rigor review of 0.1.41: reruns unchanged (`HistoryKeyStep.cfg` 0, 1133 distinct states), but the model no longer matches the code: a search lights rows and never replaces the list, `KeyWait.list` and `search_page` are gone, so `StepInOwnList` holds trivially (one list) and `ResultsNotCut` has no results list to cut. Kept for the history's own paging. |
| `StashRows` | `git::weave_stashes`, `graph::weave` (`src/git.rs`, `src/graph.rs`); `Store::step_selection` -> `wait_for_page` (`Marks.pending` `KeyWait`), `follow_pages` (the key step and `Marks.pending_scroll`), `reveal_stash`, `select`, `select_stash`, `select_stash_row`, `load_more`, `refresh_focusing`'s apply letting a dropped stash's selection go (`src/store.rs`); the sidebar's stash press (`src/shell/sidebar.rs`) | a ↓ pressed on the last loaded row and applied when the page lands selects the row right below the one it was pressed on (`StepLands`); the history is never paged on for a stash no longer on the list (`NoPagingForGone`); a sidebar press's wait for a stash row ends (`ScrollEnds`) | 2026-12-04, rigor review of stash rows in the history (uncommitted on `f2c439d`), history c1 c2 / c3 / c4 over 3 pages, stashes s1 (base on page 2), s2 (base on page 3), s3 (unreachable base), all newer than c2: `StashRowsAsWritten.cfg` (the code) exits 12 on `StepLands` in 4 states (c2 selected, ↓ at the last loaded row waits with `at = 2`, page 2 lands and `weave` inserts s1 between c1 and c2, `reveal_row(2)` selects c2 again; with two stashes inserted it selects a row above); `StashRowsAsWrittenScroll.cfg` (the code) exits 12 on `NoPagingForGone` (sidebar press on s1, its base on page 2: `pending_scroll`, a page read; s1 dropped; `follow_pages` sees no row and `more` and pages on); `StashRows.cfg` (both suggested fixes) passes with `ScrollEnds` under weak fairness of `Land` (333 distinct states). Placement is reduced to "between c1 and c2 in list order" (all stashes newer than c2); a stash pushed at the top while a step waits, the setting and the search turning weaving off, and failed page reads are left out. `HistoryKeyStep` and `HistoryPage` count rows in pages and assume a page only appends rows; with stashes woven in that no longer holds, which is what this model adds |
| `StashRowsByTime` | `git::weave_stashes`, `graph::weave` (placement by time); `Store::step_selection` -> `wait_for_page` (`KeyWait.anchor`), `follow_pages` (`pending_scroll`, the key step), `reveal_stash`, `select`, `select_stash`, `select_stash_row`, `load_more` (`Loads.limit`), `refresh_focusing` / `Loads::finish` (src/store.rs); the sidebar's stash press | a page landing only adds rows below those listed (`PageAppends`); a waiting ↓ selects the row right below the one it was pressed on and is not used up while no row is below it (`StepLands`); no page is read for a stash no longer listed (`NoPagingForGone`); a sidebar press's wait never scrolls the history to its stash after the user selected another row (`RevealNoYank`); a waiting key step never replaces a later sidebar selection (`StepNoOverride`); the wait ends (`ScrollEnds`) | 2026-12-04, rigor review of the stash-rows fix round (uncommitted on `f2c439d`). History c1 c2 / c3 / c4 over 3 pages with times 8 3 6 1 (topo order not time order); stashes s1 (base c3, t 7), s2 (base c4, t 2), s3 (base gone, t 5), s4 (base c1, t 9) pushable in a terminal; loads carry the limit and the stash list they read and apply newest-generation-wins; at most 2 terminal pushes/drops. `StashRowsByTime.cfg` (the code) passes `TypeOK`, `PageAppends`, `NoPagingForGone`, `ScrollEnds` (19592 distinct states); `StashRowsByTimeYank.cfg` (the code) exits 12 on `RevealNoYank`; `StashRowsByTimeLost.cfg` (the code) exits 12 on `StepLands`; `StashRowsByTimeOverride.cfg` (the code) exits 12 on `StepNoOverride`; `StashRowsByTimeFixed.cfg` (the three suggested fixes) passes all six (6820 distinct states); mutations `HoldBack` (the earlier placement) exits 12 on `PageAppends`, `NoRecheck` on `NoPagingForGone`, `NoAnchor` on `StepLands`. `follow_pages` is modelled as running on every applied load (the code reruns it only when the row count or `more` changes); search, the setting, End, failed reads and `pending_reveal` are left out. Supersedes `StashRows` for the placement rule. Rerun 2026-12-04 on the stash-graph fix round: every config above gives the same exit code; the code now matches `SelectClearsScroll = TRUE` with `BelowCheck` and `PressClearsStep` FALSE, which `StashRowsByTimeCode.cfg` models (passes, 16017 distinct states), with `StashRowsByTimeCodeLost.cfg` and `StashRowsByTimeCodeOverride.cfg` exiting 12 |
| `StashLanes` | `graph::layout_kinds` (`plain`, `base_unwaited`, `nth_free`, the fork loop, `dashing`, `Row.dashed`), `graph::strokes`, `history::paint` (src/graph.rs, src/shell/history.rs) | a stash branches off the commit it was made on on a lane of its own (`OwnLane`) and its dashed grey line runs from its mark to that commit's node, where it turns in (`ReachesBase`, `AllTheWay`); no commit-to-commit line is dashed (`NoPlainDashed`) | 2026-12-04, review of the stash-graph fix round (uncommitted on `f2c439d`). Every topo-ordered history of N rows is generated as it is laid: each row a commit (0-2 parents) or a stash (0-1 parent, a commit), parents among the rows below or ids past the loaded rows (`Beyond`, a page not loaded), nothing waiting for a stash. `StashLanes.cfg` (the code, N = 4, Beyond = 2) exits 12 on `AllTheWay` in 3 states: stash s on b, then merge m with parents (x, b): the fork loop's `lanes.iter().position(|l| *l == Some(parent))` finds the stash's lane, clears its `dashing` bit, and b then takes that lane (`plain`): s and b on one lane, no turn-in, the line solid below m. Reproduced on a copy of `src/graph.rs` (s lane 1, b lane 1, `b.merges_in == 0`). `StashLanesFix.cfg` (a fork skips dashing lanes) passes (51537 distinct states), `StashLanesFix5.cfg` (N = 5, Beyond = 1) passes (145541); the fix also passes every `graph` unit test on the copy. `StashLanesBefore.cfg` (the layout before the round) exits 12 on `OwnLane` (a stash on a tip: the tip takes the stash's lane). Lane colours, `MAX_LANES`, the WIP connector and pixel geometry are left out |
| `FileViewRefresh` | `Store::open_file` / `read_file_log` / `file_entries` / `follow_file` (`src/store/inspect.rs`), `refresh_focusing`'s apply (`src/store.rs`); a commit of the file made in githago or a terminal, seen by the watcher | once nothing is loading and the window has read the disk, FILE HISTORY lists every commit that touched the file (`ListsDisk`); the work in progress selected and then committed, the selection is the commit that took it (`WipCommittedSelectsIt`) | 2026-12-01, rigor review of finding things' fix round (uncommitted on `93bdb9b`), `MaxCommits = 3`, `MaxLoads = 3`: `FileViewRefreshAsWritten.cfg` (`Reread = FALSE`, the code) exits 12 on `ListsDisk` (open_file's `git log --follow` reads, the file is committed, the watcher's read applies, the list lands one commit short and stays so); `FileViewRefreshAsWrittenWip.cfg` (the code) exits 12 on `WipCommittedSelectsIt` (the work in progress selected, committed in a terminal, the watcher's read applies: `follow_file` selects `log.first()`, the commit before the user's, whose diff and blame then show); `FileViewRefresh.cfg` (`Reread = TRUE`, a suggested fix) passes both (2609 distinct states). The diff's and blame's own reads, Try again, paging and errors are left out. Fixed in the review round: `refresh_focusing`'s apply calls `reread_file_log` when the HEAD commit or whether the file is changed moved, and `follow_file` sets `at` to `None` when the work in progress goes; `FileViewRefresh.cfg` is now the code (exit 0, 2609 distinct states), `FileViewRefreshAsWritten.cfg` and `FileViewRefreshAsWrittenWip.cfg` model the code before and exit 12; `tests/file_history_commit.rs` (a terminal commit of the selected work in progress: listed and selected) fails without the re-read and passes with it |
| `FileViewReread` | `Store::read_file_log(reread)` / `reread_file_log` / `retry_file` / `follow_file` (`src/store/inspect.rs`), `refresh_focusing`'s apply (`src/store.rs`); git failing on a re-read | once no read is in flight and the snapshot is the disk, FILE HISTORY is not left loading (`NotStuck`) and a list with commits has a row selected (`Selected`) | 2026-12-01, rigor review of the FileViewRefresh fix (uncommitted on `93bdb9b`), `MaxCommits = 3`, `MaxFails = 2`: `FileViewReread.cfg` (`Fix = FALSE`, the code) exits 12 on `NotStuck` (open_file's read in flight, a terminal commit applied, `reread_file_log` stops the first read, the re-read fails and returns: `Load::Loading` for good, no Try again); `FileViewRereadSelected.cfg` (the code) exits 12 on `Selected` (work in progress selected, committed, `follow_file` sets `at` None, the re-read fails: nothing selected); `FileViewRereadFix.cfg` passes (897 distinct states). Snapshot reads are one step (their ordering is `FileViewRefresh`'s); paging and blame left out. Fixed in the review of finding things: `read_file_log` keeps the list on a failure only while it is `Load::Ready` (git's line in the pane's note, with Try again), else shows `Load::Failed`, and selects the first entry when nothing is; `FileViewRereadFix.cfg` is now the code (exit 0), `FileViewReread.cfg` and `FileViewRereadSelected.cfg` model the code before and exit 12; `tests/file_history_reread.rs` (a terminal commit of the selected work in progress, the re-read failing: the list stays with its first row selected, Try again lists the commit). Try again with a list shown (new: the model's `Retry` is from `Failed` only) reads as far as shown and keeps the list if it fails |
| `FileHistoryReturn` | History / Blame in a single-file diff's header and Back to it: `Store::open_file` / `close_file` / `leave_file` / `end_file`, `Inspect.back` (`src/store/inspect.rs`), `diff_pane`'s first effect run reading `Return` and `DiffMotion::close` / `fade_in` / `enter` (`src/shell/diff.rs`), mod.rs's diff pane `when` | once no exit plays and the file view is closed, the middle shows the diff the user last asked for (`ShowsAsked`), it can be seen (`VisibleWhenOpen`), and Esc / Back on it is not ignored (`CloseLive`) | 2026-12-14, rigor review of file history from a diff (uncommitted on `517d01e`), 2 sources, `MaxOpens = 5`, 3 close tasks: `FileHistoryReturnAsWritten.cfg` (`Fix = FALSE`, round 1) exits 12 on `VisibleWhenOpen` (Esc or the header's Back starts the exit, History / ⇧⌘H within its 180 ms, Back from the file view: `Return::Still`, no motion, the pane rests at opacity 0 with `closing` Some); `FileHistoryReturn.cfg` (`Fix = TRUE`, the code since round 2) passes (3123 distinct states). Round 3 sets the scroll offset on the diff view's first layout (no 50 ms hold, no opacity 0): not modelled, nothing in the model hides the pane for it any more. DiffReopen's tab switch is left out here; untimed |
| `FileHistorySeek` | `Store::open_file` from a commit's file diff (`at` = the commit, `seeking`), `read_file_log`'s `keep` / `seeking` / `given_up`, `file_log_more`'s page-on, `select_file_commit`, `reread_file_log`, `retry_file`, `follow_file`'s blame rev, `file_view.rs`'s origin (`src/store/inspect.rs`, `src/shell/file_view.rs`); git failing a read or a page | opened on commit X, with no read failed and the user not moving, once nothing loads X is listed and selected (`FindsIt`); the middle stays on X until the user moves (`StaysOnIt`); Blame's header names the commit it blames (`BlameNamesIt`) | 2026-12-14, rigor review of file history from a diff (uncommitted on `517d01e`), `Pages = 3`, X on page 0..3, 2 re-reads, 2 retries, 2 failures: `FileHistorySeek.cfg` (the code) passes `FindsIt` (2240 distinct states); `FileHistorySeekOnePage.cfg` (mutation: no page-on) exits 12; `FileHistorySeekStays.cfg` (the code) exits 12 on `StaysOnIt` (first read fails, Try again lands with `seeking` already false: `at` = the newest commit; or X never listed, the watcher's re-read selects the newest); `FileHistorySeekBlame.cfg` (the code) exits 12 on `BlameNamesIt` (X not in the log: header `At X`, blame read at HEAD). One read slot (every start restarts `log_stop`); the blame read's own ordering and the work in progress left out |
| `FileHistoryBlameAt` | extends `FileHistorySeek` with `follow_file`'s Blame arm (the wait on `seeking`, `Inspect::blame_target`) and `read_blame`'s still-current check (`src/store/inspect.rs`), `file_view.rs`'s origin | once the blame read settles, the header never says `At X` over HEAD's blame (`NeverHeadUnderX`); with nothing loading and no search, the blame shown is the commit the header names (`BlameNamesItNow`); the blame is not left waiting on a search with nothing loading (`BlameNotStuck`) | 2026-12-14, rigor re-review (round 2) of file history from a diff, same bounds as `FileHistorySeek`: `FileHistoryBlameAt.cfg` (the code, now with `BlameNotStuck` too) passes (12311 distinct states); `FileHistoryBlameAtRound1.cfg` (`BlameMode = "head"`, round 1) exits 12 on `NeverHeadUnderX` (X never listed, a page read fails, blame at HEAD under `At X`); `FileHistoryBlameAtStuck.cfg` (`Mutation = "errKeepsSeeking"`, the code before round 3) exits 12 on `BlameNotStuck` (a page read for X in flight, the watcher's `reread_file_log` stops it, the re-read fails with a list shown: `read_file_log` returned before touching `seeking`, so Blame stayed Loading until Try again; fixed in round 3: the branch clears `seeking`). Renames (the path at X), the work tree's row and the blame cache are left out |
| `CommitPaneFollow` | the file view's Commit pane: `Inspect::commit()`, `Store::follow_commit_pane` (its `detail_read` number), `Store::switch_file` (`src/store/inspect.rs`), `details::commit_pane`'s body per commit id (`src/shell/details.rs`) | pressing another file in the Commit pane keeps the pane on the same commit, never blank, until the user picks a row (`KeepsCommit`), without reading its details again (`NoReread`); with no detail read in flight, the details shown are the pane's commit's (`DetailIsPane`) | 2026-12-14, rigor review round 3 (column layout), commits A, B, files f, g, opened from a diff or from the history, 4 user steps: `CommitPaneFollow.cfg` (`Fix = TRUE`: `switch_file` sets `origin` to the shown commit, the code since round 4; rerun 2026-12-14 round 4) passes (152 distinct states); `CommitPaneFollowAsWritten.cfg` (the code before round 4) exits 12 on `KeepsCommit` in 2 steps (opened from the history on A, press g in CHANGED FILES: the list is Loading, `selected()` is None and `origin` is None, so `commit()` is None and the body is emptied); `CommitPaneFollowAsWrittenReread.cfg` exits 12 on `NoReread` (the list lands, `wanted` goes None to A: a new read, Loading, the body rebuilt and rising); `CommitPaneFollowAsWrittenDetail.cfg` (the code before round 4) passes `DetailIsPane`; `CommitPaneFollowNoGuard.cfg` (mutation: no `detail_read` check) exits 12. The seek's paging (FileHistorySeek), the `held` copy of the history's details (sets the same commit at once), the work in progress and read failures are left out; effects run atomically with the change that moves them |
| `WorkspaceSaveQuit` | `Workspace::save` (`saving` / `dirty`, the write in `blocking`), `Saved::write` (tmp file + rename), `Saved::write_newest` (one write at a time, an older list never over a newer), the `on_app_quit` listener in `Workspace::new` (`src/workspace.rs`); the quit (NSApp terminate exits the process) and a crash | after a quit or crash, workspace.json is a whole list (`WholeFile`); after a quit, the list as it was then (`Newest`) | 2026-12-01, rigor review of the performance batch (uncommitted on `83d5e90`), then its fix, `MaxChanges = 3`: `WorkspaceSaveQuit.cfg` (`Atomic`, `QuitWrite`, the code) passes both (80 distinct states); `WorkspaceSaveQuitAsWritten.cfg` (`std::fs::write`, no write at quit: the first version) exits 12 on `WholeFile` (a tab closed, the save task truncates workspace.json, Cmd-Q before the bytes are written: next launch reads no tabs); `WorkspaceSaveQuitBefore.cfg` (`Sync = TRUE`, the code before the batch) passes both (12 distinct states); `WorkspaceSaveQuitNoQuitWrite.cfg` exits 12 on `Newest` (a quit before the task runs); `WorkspaceSaveQuitNotAtomic.cfg` exits 12 on `WholeFile` (a crash mid-write). A write at quit cut off by `QUIT_TIMEOUT` (200 ms) leaves the previous whole list (not modelled: the same file as a crash before it) |
| `FetchNoReload` | `git::background_fetch` / `fetched_refs` (`src/git.rs`), `Store::background_fetch`'s `fetched` and `refresh` (`src/store.rs`); a fetch made outside githago | once a background fetch has finished and its read (if any) landed, with nothing changed on disk since, the window shows the refs on disk | 2026-12-01, rigor review of the performance batch, then its fix, `MaxPush = 2`: `FetchNoReload.cfg` (`Compare = "snapshot"`, the code: the refs after the fetch against the shown snapshot's `remote` and `tags`) passes (145 distinct states); `FetchNoReloadAsWritten.cfg` (`"beforeafter"`, the first version) exits 12 on `Fresh` (a push, a terminal or editor `git fetch`, then githago's background fetch sees the same refs before and after and reads nothing: the remote branches and ahead/behind stay stale); `FetchNoReloadBefore.cfg` (`"always"`, the code before the batch) passes (173 distinct states). Local commits made outside githago are left out: the watcher (`Watcher`) reads those |
| `WorkspaceQuitRace` | `Saved::write_newest` (the `WRITTEN` lock, the seq check), `next_seq`, `Workspace::save`'s loop, the `on_app_quit` listener (`src/workspace.rs`); the save task's blocking write still running while the engine waits for the quit write, and the process exiting at any point after the quit (`QUIT_TIMEOUT`) | once the process has exited, workspace.json is a whole list (`WholeFile`); once the quit write has landed, it is the list at the quit (`Newest`) | 2026-12-01, rigor review of the performance batch's fix round, `MaxChanges = 3`: `WorkspaceQuitRace.cfg` (the code) passes (584 distinct states); `WorkspaceQuitRaceUnguarded.cfg` exits 12 on `Newest` (a save task's list 1 waits for the lock behind the quit's list 2, then lands over it); `WorkspaceQuitRaceUnlocked.cfg` exits 12 on `WholeFile` (the quit write truncates the shared workspace.json.tmp, the save task renames it over workspace.json, exit). A write that fails but still records its seq is left out |
| `FetchLoadsRace` | `Store::background_fetch`'s `fetched` (the refs after the fetch against `this.snapshot`), `Store::refresh`, `Loads::start` / apply (`src/store.rs`), `Snapshot::load_upto`'s ref read on its blocking thread; `refresh` calls in flight while the fetch runs | once the fetch has finished and no load is in flight, the window shows the refs on disk | 2026-12-01, rigor review of the performance batch's fix round, `MaxLoads = 2`: `FetchLoadsRace.cfg` (the code before) exits 12 on `Fresh`; `FetchLoadsRaceInFlight.cfg`, the code since (also read again when `in_flight > 0`), passes (168 distinct states). Fetches made outside githago are in `FetchNoReload` |
| `Watcher` | `Store::watch` / `tick` / `checked`, `Store::refresh_as` with `Snapshot::load_signed` (the signature taken before the read, every load the first too; the baseline on apply; a closed tab's read dropped), `Loads::start` / `finish` (the watcher flag), `Store::start` (the operation's own read), the watcher's lifetime with `repository()` (`src/shell/mod.rs`), `Workspace::show` / `close`, `git::signature`, `git::files_signature` (`src/store.rs`, `src/git.rs`); `tests/watcher.rs`, `tests/watcher_files.rs` | no watcher load starts for a hidden or closed tab or during an operation, none applies over a newer load or to a closed tab, one burst of writes is read once, and a shown tab checked since the last write with nothing pending or in flight shows the disk | 2026-12-01, everyday git part 1 (uncommitted on `ce7e048`), Tabs = {1, 2}, MaxDisk = 2, MaxGen = 4 (writes and operations on the first tab): `Watcher.cfg` (the code) passes (1,427,973 distinct states); `WatcherHidden.cfg` exits 12 on `NeverHidden`, `WatcherNoBusyGate.cfg` on `QuietDuringOp`, `WatcherNoGeneration.cfg` on `NoStaleOverOp`, `WatcherNoCloseStop.cfg` on `NeverClosed`, `WatcherNoDebounce.cfg` on `OneForBurst`. Found while writing it: a further change seen while armed kept the first arming's `started`, so a Refresh started between the two let the watcher drop the second (`Fresh`, until the next check); `checked` now re-arms from the current `Loads.started`. The 2 s ceiling is left out. `LazyTabs`, `FetchNoReload`, `FetchLoadsRace` and `StoreRefresh` were rerun unchanged: the watcher's `refresh` is one more `refresh` starter, which their `StartLoad` / `Refresh` actions already allow, so their results stand. Rigor review of the fix round found the model's `disk` (every write visible to a check) untrue of the code: saving a file already Modified changed no status line, so the open diff stayed stale. Fixed: each check (with the status every 2 s, and every 200 ms while there are at most 500 changed files) also compares the changed files' size and mtime (`git::files_signature`) with the ones the load read (`Snapshot::files`, `None` when one was written during the read), so `Write` is now true of the code and the results stand; `tests/watcher_files.rs`. The watcher's own index repair (`IndexLock`) is one more disk write, as a terminal's is |
| `WatcherFirstRead` | `Store::refresh_as`'s blocking closure and `Snapshot::load_signed` (`src/git.rs`: rev-parse, `git::signature`, then the reads); `Store::tick` / `checked` (`src/store.rs`); `tests/watcher_first_read.rs` | with no load in flight, nothing pending and a check since the last write, the window shows the repository on disk | 2026-12-01, rigor review of everyday git part 1 (uncommitted on `ce7e048`), `MaxDisk = 2`, `MaxGen = 3`: `WatcherFirstRead.cfg` (`SignFirst = FALSE`, the code) exits 12 on `Fresh` (Store::shown's first load reads the refs, a terminal `git branch` lands, the load signs after it and is applied: baseline = the new refs, view = the old; every check after finds no change, and a refs-only change is not in the 2 s status compare). Reproduced headless in a scratch copy (a test holding the first load with `load_hold::hold_next`, `git branch zz` in between: the branch never shows, 0 watcher loads; a control with the branch made after the first read shows it). `WatcherFirstReadSignFirst.cfg` (sign before every read; tried in the copy by resolving the git dirs with `rev-parse` before the read: the repro passes) passes (3950 distinct states). `Watcher.tla` models every load as signing before reading, so it did not see this. Fixed the same day: `Snapshot::load_signed` signs right after its rev-parse, before the six reads (the index refresh added between them then was removed in the next round, `IndexLock`), for every load, and the after-read arm is gone; `WatcherFirstReadSignFirst.cfg` is now the code and passes (3950 distinct states), `WatcherFirstRead.cfg` (the first version) is kept as a mutation and exits 12 on `Fresh`; the repro is `tests/watcher_first_read.rs`, which passes. `Watcher.tla`'s `Start` (signs as it starts) is now true of the code, so its results stand |
| `StashReach` | `git::weave_stashes` (a listed base is the stash's parent, with no cut), `graph::layout_kinds` with the fork fix, `history::stash_info`'s label (src/git.rs, src/graph.rs, src/shell/history.rs) | no stash holds a dashed lane down to the bottom edge of the loaded rows (`NoDashToBottom`); a stash whose base is listed branches off it however far below (`ListedDrawn`), and what is drawn reads right (StashLanes' four invariants) | 2026-12-04, graph-bands fix round 3 (uncommitted on `e1f2c7f`), N = 5 rows, Beyond = 1: `StashReach.cfg` (the code, `More`) and `StashReachLast.cfg` (nothing more) pass; `StashReachBefore.cfg` (e1f2c7f's rule) exits 12 on `NoDashToBottom`; `StashReachNone.cfg` (every stash stands alone) exits 12 on `ListedDrawn`. The earlier `STASH_REACH` cut (a base more than 200 rows below stood alone) is gone: measured on crepe (24795 commits, 29 stashes) it left **0 stashes with a connector** (every listed base is 2296-2862 rows below its stash in `--topo-order`), so the model's `Reach`, `DashWithinReach` and `StashReachNoCut.cfg` went with it. Concurrent stash lanes are one per stash whose base is loaded; pixel geometry is left out |
| `AvatarCache` | `Store::ask_checks`'s apply (`Hubbing.avatars`, `evict_avatars` past `AVATARS_MAX`), `Asking::want` / `refresh` (src/store/hubbing.rs), `github::parse_avatars`, `graph_avatar_dot`'s `url` (src/shell/history.rs) | a listed commit whose GitHub answer has come shows its author's portrait until something asks again | 2026-12-04, graph-bands fix round 3, 4 commits by 4 authors, 2 listed, Max = 1 (stands for 4096): `AvatarCacheAsWritten.cfg` (the code before, which cleared the map past the bound) exits 12 on `Portrait`; `AvatarCacheEvict.cfg` (the code: past the bound only the listed rows' authors stay, checks kept for the listed rows) passes, as do `AvatarCache.cfg` (never clear) and `AvatarCacheRekey.cfg`. Generation gating (`finish(generation)`) is assumed, not modelled; `StoreRefresh` covers loads |
| `StashById` | `git::StashOp::run` / `stash_ref` (`src/git.rs`): the place of the stash's commit looked up by one git, the pop / apply / drop of `stash@{n}` by a second | the stash an operation removes is the one the user chose | 2026-12-01, rigor review of everyday git part 1, `MaxPush = 2`: `StashById.cfg` (the code) exits 12 on `Right` (lookup finds `stash@{0}`, a `git stash push` elsewhere makes the chosen one `stash@{1}`, drop removes the new one); `StashByIdCommit.cfg` (act by commit, or re-check in the same step) passes. The window is two git processes wide; the busy gate is per store, so another tab on a worktree of the same repository can be the pusher |
| `IndexLock` | `Snapshot::load_signed` (no index write), `git::repair_index` / `index_writer` / `stale_index` (`src/git.rs`), `Store::tick` (the repair from an idle check), `Store::start` (the operation's work under `index_writer`), `Store::refresh_as` (`src/store.rs`); a git run in a terminal; `tests/index_lock.rs`, `tests/watcher_files.rs` | an operation the user started never fails because githago's own read or repair holds `.git/index.lock`; nor does a git run in a terminal because of a read (what `GIT_OPTIONAL_LOCKS=0` is for) | 2026-12-01, rigor review of everyday git part 1's fix round (uncommitted on `ce7e048`), `MaxLoads = 3`: `IndexLock.cfg` (that round: every load ran `update-index --refresh`) exits 12 on `OwnReadNeverFailsOp` (a load starts, its refresh takes index.lock, the user's Commit / Stage / Stash runs its git, which finds the lock and fails with "File exists"); `IndexLockTerminal.cfg` exits 12 on `TerminalUnharmed` (same, a terminal `git add`); `IndexLockOptional.cfg` (no load writes) passes (50 distinct states); `IndexLockMutex.cfg` passes `OwnReadNeverFailsOp` alone (102). Shell repro in a scratch repository (3000 files): `git update-index -q --refresh` in a loop beside 100 `git add` gives 39-40 `index.lock: File exists` failures; with `GIT_OPTIONAL_LOCKS=0 git status` instead, 0. Fixed the same day: loads write nothing again; a stale index (files touched, content the same, which made every 2 s status hash them) is repaired by the watcher's check alone, when its status took 25 ms or more and `git diff-files` lists a path the status does not call changed, at most every 10 s, skipped while `index.lock` is there or an operation holds the per-repository `index_writer` lock its work runs under. `IndexLockRepair.cfg` (the code; `Repair`, `Mutex`) passes (330 distinct states); `IndexLockRepairNoMutex.cfg` exits 12 on `OwnReadNeverFailsOp`; `IndexLockRepairTerminal.cfg` exits 12 on `TerminalUnharmed`: a terminal git can still meet the repair, which is rare (stale index only, about 10 ms, at most every 10 s) and accepted. `tests/index_lock.rs` (Stage then Commit at once; a terminal `git add` 100 times beside repeated Refresh) fails 1-3 of 100 with the first round's refresh put back, passes with the code; `tests/watcher_files.rs` checks one repair, not one per check. One load at a time; githago's own ops against each other are behind the busy gate and left out |
| `BranchDelete` | `confirm_delete` (`src/shell/branch_menu.rs`: `git::merged_at` on a blocking thread, then one or two native alerts, then `Store::branch_op(Delete { expect: Some(confirmed), .. })`), `git::Tips`, `Confirmed::delete`, `BranchOp::Delete` (`src/git.rs`) | a delete that leaves commits unreachable has had the user's "Delete anyway" on an alert naming that many commits | 2026-12-01, rigor review of everyday git part 1's fix round, `MaxUnmerged = 2`, two moves: `BranchDelete.cfg` (that round: counted before the alerts, `-D` after) exits 12 on `ForceNamed` (the count is 0, the first alert says "nothing is lost"; while it is open a terminal commit on the branch, a `git reset` of HEAD's branch or a background fetch rewinding the upstream makes 1 commit only the branch's; "Delete" runs `-D` and loses it with no red alert). The window is the alerts' whole life, not a few milliseconds. Fixed the same day: the count is taken at resolved commits (`Tips`: the branch, HEAD, the upstream), which the confirmed delete reads again in its own work and refuses on any change ("BRANCH changed since you confirmed; try again."), then `git update-ref -d refs/heads/<name> <tip>` (compare-and-delete) and the config section; a count above 0 also needs `force`. `BranchDeleteRecheck.cfg` (the code) passes (91 distinct states); `BranchDelete.cfg` is kept as a mutation. Unit test `git::tests::a_confirmed_delete_is_refused_when_the_count_moved` |
| `IndexMutex` | `Store::tick` (the check, and its repair, started only with nothing busy), `git::repair_index` (`try_lock`, the `index.lock` test, `update-index`), `git::index_writer` in `Store::start` (`src/store.rs`, `src/git.rs`) | an operation the user started never fails because githago's own repair holds `.git/index.lock`, and it always gets past the mutex | 2026-12-01, rigor review of everyday git part 1's second fix round (uncommitted on `ce7e048`), `MaxOps = 2`, `MaxRepairs = 2`, a terminal git: `IndexMutex.cfg` (the code) passes `OwnNeverFailsOp` and `OpProceeds` under weak fairness (130 distinct states). `IndexLock.tla` lets the repair start only while no operation runs and folds `try_lock`, the lock-file test and git's O_EXCL into one step; here the tick's gate, the `try_lock`, the test and git are apart, and an operation can set `busy` between the tick and the repair. `IndexMutexNoTryLock.cfg` (the repair trusting the tick's busy gate) exits 12 on `OwnNeverFailsOp` (tick, repair's update-index takes index.lock, the user's Stage starts and its `git add` finds it), so the `try_lock` is what holds the promise. Both use `Store::root()` (the snapshot's `rev-parse` top level) as the mutex key, so they are the same mutex |
| `InProgress` | `Store::merge`, `Store::sync(Pull)`, `Store::act` (cherry-pick, revert, rebase onto), `Store::stash_op` (a stop recorded in `Progress.stash`), `Store::continue_op` / `abort_op` / `skip_op` / `take_file` / `mark_resolved` through `Store::run_then`; `operation::merge`, `git::pull`, `actions::stops` (a stop is `Ok`), `operation::continue_op` (the `unmerged` recheck, then the command), `operation::abort`, `operation::skip`; `Operation::read` in `Snapshot::load_signed`; `git::signature` (the in-progress markers); `Store::tick` / `checked` (`src/store.rs`, `src/operation.rs`, `src/git.rs`, `src/actions.rs`); `tests/conflict_merge.rs`, `tests/conflict_rebase.rs`, `tests/reopen_mid_merge.rs` | an operation the user started that stopped is never aborted without an Abort press; Continue's command never runs over a conflicted path; Continue, Abort, Skip and other operations never overlap; with nothing in flight and the watcher's baseline at the disk, the banner shows exactly when an operation is in progress (one ended in a terminal included); an older read never applies over a newer one | 2026-12-01, everyday git part 2 (uncommitted on `fb78fca`), `MaxConf = 2`, `MaxStarts = 4`, `MaxOutside = 2`, `MaxGen = 6`: `InProgress.cfg` (the code) passes (283,648 distinct states); `InProgressAutoAbort.cfg` (abort on stop, the code before) exits 12 on `NoAutoAbort`; `InProgressNoRecheck.cfg` (Continue trusts the banner's count while a terminal `checkout -m` re-conflicts a file) exits 12 on `ContinueClean`; `InProgressUngated.cfg` (Continue outside the gate) exits 12 on `OneAtATime`; `InProgressNoMarker.cfg` (the signature without the marker files: a terminal `git merge --quit` changes nothing else) exits 12 on `BannerTrue`. The recheck and the command are one step in the model: one thread, microseconds apart, and git's commit and `--continue` refuse unmerged paths under `index.lock` for what is left. githago's own rewrites (Reword, Drop, Move) still abort (`actions::abort`) and are left out |
| `PartialStage` | `Store::apply_part` (`src/store.rs`) through `Store::run_then` and `Store::start` (`git::index_writer`); `operation::apply_part` (the reread compared byte for byte with the diff shown, `git::snapshot` before a discard, `git apply`), `hunks::patch` (`src/operation.rs`, `src/hunks.rs`); `git::repair_index` (the mutex); a terminal; `tests/hunks.rs`, `tests/partial.rs` | an apply puts into the index exactly the chosen lines of the diff at the contents it applies to; a terminal's change of the index or work tree is never reverted; no discard changes the work tree before its stash copy exists | 2026-12-01, everyday git part 2 (uncommitted on `fb78fca`), `MaxV = 2`, `MaxOutside = 3`, `MaxStarts = 3`: `PartialStage.cfg` (the code) passes (4831 distinct states); `PartialStageNoRecheck.cfg` (the patch cut from the diff shown) exits 12 on `OnlyChosen`; `PartialStageRecheckOutsideLock.cfg` (the reread before `index_writer`: the wait for a repair holding the mutex lies between the reread and the apply, and a terminal's work-tree change lands there) exits 12 on `OnlyChosen`; `PartialStageCopyAfter.cfg` (discard, then stash) exits 12 on `DiscardCopied`. `NoLostExternal` holds in every config: `git apply` checks the patch's context against what is there and changes all or nothing, so it is the context check, not the lock, that keeps a terminal's change; the brief expected the outside-lock mutation to fail it, and the model says it fails `OnlyChosen` instead. Inside the mutex the reread and the apply are one step (one thread, back to back); a terminal can still change the work tree in those microseconds, which the next read shows |
| `StashStop` | `Store::stash_op` (its `Ok(true)` callback sets `Progress.stash` in `Store::start`'s batch, before the operation's read starts), `Store::refresh_focusing` (an applied snapshot with no conflicted file clears `Progress.stash`, and with no operation also `Progress.resolved`), `Loads::finish`, `Store::operation` (`src/store.rs`); `StashOp::run` (`src/git.rs`) | once nothing is loading or running, while a stopped stash's conflicts are on disk and the user has not pressed Done or Abort, the banner is the stash's ("Applying stash X", its Abort, its sides) | 2026-12-01, rigor review of everyday git part 2 (uncommitted on `fb78fca`), `MaxGen = 3`: `StashStop.cfg` (the code) exits 12 on `StashBanner`: a read is in flight (toolbar Refresh, tab shown, the previous operation's read; `run_then` checks `busy` only), Pop starts and stops on conflicts, the callback sets `Progress.stash`, then the older read (no conflicts, generation newer than the last applied) applies and clears it; the pop's own read then shows the conflicts as a bare `Operation::conflicts` ("Files in conflict", no Abort, no stash name). `StashStopGen.cfg` (the flag keeps `Loads.started` at the time it was set; only a read with a later generation clears it) passes (683 distinct states). Fixed in the review round: `Loads.stash_from` keeps it, and `refresh_focusing` clears `Progress.stash` and `Progress.resolved` only from a read with a later generation; `StashStopGen.cfg` is now the code, `StashStop.cfg` the mutation. `InProgress.tla` models a stopped stash as a marker on disk, which it is not, so it did not see this |
| `TakeFile` | `changes::resolve_menu` (built from the row shown), `Store::take_file` through `run_then`, `operation::take_file` / `operation::stages` (`src/shell/changes.rs`, `src/store.rs`, `src/operation.rs`) | a Take never deletes the file unless the side taken deleted it | 2026-12-01, rigor review of everyday git part 2, `MaxOutside = 2`: `TakeFile.cfg` (the code) exits 12 on `NoSurpriseDelete`: the menu is open on a conflicted row, the file is resolved meanwhile (a terminal `git checkout --ours f && git add f`, or githago's own Mark resolved whose read has not landed), the user picks Take ours (or theirs); `stages` finds no stage 2 or 3 and takes that as "that side deleted it", and `git rm` removes the file from the index and work tree (it refuses only when the index differs from HEAD). Shell repro in a scratch repository: a content conflict, `git checkout --ours f && git add f`, then `git --literal-pathspecs rm --quiet -- f` exits 0 and `f` is gone (`D  f`). `TakeFileRecheck.cfg` (refuse when `ls-files -u` lists no stage for the path) passes (36 distinct states). Fixed in the review round: `operation::stages` reads `ls-files -u` once and returns none for a path that is not unmerged; `take_file` then refuses ("f is no longer in conflict, so nothing was taken.") and runs nothing; `TakeFileRecheck.cfg` is now the code, `TakeFile.cfg` the mutation |
| `TakeConfirm` | `changes::confirm_take` / `operation::edited_since_stop` (at the click, on a blocking thread: the work-tree file's cleaned blob against `merge-file --object-id` of the index stages with the labels and marker size of the file's own markers, or a side's stage; anything not shown to be git's counts as edited), `Store::take_file` / `operation::take_file` (`src/shell/changes.rs`, `src/operation.rs`, `src/store.rs`); lazy tabs (a hidden tab is not read, `Watcher.tla`) | a Take never replaces the user's edits to the file without the red confirm | 2026-12-01, rigor review of everyday git part 2, second round, then its fix (uncommitted on `fb78fca`), `MaxV = 5`: `TakeConfirmStages.cfg` (the code: no map, compare with git's conflict from the index stages; the stop made while the tab was hidden) passes (161 distinct states); `TakeConfirm.cfg` (mutation, the code before: `Store::note_conflicts` hashed the file when the first applied read listed it) exits 12 on `NoSilentReplace`: Stop, Edit, Show, ReadStart, ReadApply (the hash recorded is of the edited file), Take with no confirm; `TakeConfirmShown.cfg` (that mutation with githago reading from the start and edits only after the window lists the conflict) passes (104 distinct states). `src/operation.rs` `a_conflict_as_git_wrote_it_is_not_edited` checks the comparison for merge, diff3, zdiff3, a rebase and `checkout -m`. Left out: `take_region` (it compares the whole diff shown) |
| `TakeConfirmWindow` | `changes::confirm_take` (blocking `operation::edited_since_stop`, then the confirm if edited), `Store::take_file` -> `run_then` -> `operation::take_file` (`src/shell/changes.rs`, `src/store.rs`, `src/operation.rs`) | a Take never replaces the user's edits to the file without the red confirm, with the check and the take as two steps | 2026-12-01, rigor review of everyday git part 2, third round, `MaxV = 4`: `TakeConfirmWindow.cfg` (the code) exits 12 on `NoSilentReplace`: Click, Check (file as git wrote it: no confirm), Edit (an editor's save or autosave lands while take_file is queued, e.g. behind a background fetch's stop), Apply (`checkout --theirs` overwrites the edit, no confirm). `TakeConfirmWindowRecheck.cfg` (re-hash in the work closure, refuse when it differs) passes (34 distinct states). Left out: the confirm-answered path (the user agreed to replace; an edit after that is replaced too, as in the code) |
| `BranchDeleteWindow` | `Confirmed::delete` (`src/git.rs`: `Tips::read`, `git worktree list`, `git update-ref -d refs/heads/<name> <tip>`), run by `Store::start` | as `BranchDelete`: a delete that leaves commits unreachable has had "Delete anyway" on an alert naming that many | 2026-12-01, rigor review of everyday git part 1's second fix round, `MaxUnmerged = 2`, two moves: `BranchDeleteWindow.cfg` (the code) exits 12 on `ForceNamed`: the count is 0, the recheck passes, a terminal `git reset --hard HEAD~1` on HEAD's branch (or a terminal `git fetch` rewinding the upstream) lands before `update-ref -d`, whose compare covers the branch's tip only; the branch goes with 1 commit on no other ref and no red alert. `BranchDelete.tla` folds the recheck and the delete into one step, so it did not see this. The window is a few milliseconds (two git processes) and the commit stays in HEAD's (or the remote-tracking ref's) reflog. `BranchDeleteWindowAtomic.cfg` (one `git update-ref --stdin` transaction: `verify HEAD <oid>`, `verify <upstream> <oid>`, `delete refs/heads/<name> <tip>`) passes (90 distinct states) |
| `ZoomPill` | `shell::zoom_indicator` (`step` / `mine`, `m.reset()`, the `INDICATOR_HOLD` set_timeout, the exit's `end.await` task, `shown`) (`src/shell/mod.rs`), `Prefs::zoom_to` bumping `zoomed` (`src/prefs.rs`) | while the newest step's hold runs the pill is on screen, never fading or gone (`ShownDuringHold`); once every hold, fade and animation is over it is unmounted (`GoneWhenQuiet`); not shown before a step (`NotAtLaunch`) | 2026-12-04, review of the UI zoom (uncommitted on `e1f2c7f`, worktree `githago-zoom`), `MaxSteps = 3`: `ZoomPill.cfg` (the code, with motion) passes (58 distinct states), `ZoomPillReduced.cfg` passes (15); mutations `ZoomPillUnchecked.cfg` (the hold's `step != mine` return dropped) and `ZoomPillFadeUnchecked.cfg` (the fade task's test dropped) exit 12 on `ShownDuringHold`. The `zoom-pill` scene's hold, the label's text and the timer's length are left out; a reset's `end` is allowed to resolve or not |
| `ZoomSettle` | `shell::history`'s `settling` (effect on `t::z()`, set_timeout 150 ms) and `on_layout`'s `controls::glide` on a width jump (`src/shell/history.rs`); the same pattern as `settle` in `controls::choice` (100 ms) (`src/ui/controls.rs`) | a zoom step never glides the history's columns (`NoGlideOnZoom`) | 2026-12-04, review of the UI zoom, time in 16.7 ms frames, up to 5 steps (80 % to 150 %): the code exits 12 on `NoGlideOnZoom` in `ZoomSettleAsWritten.cfg` (keys every 2 frames, layouts within 2: the first step's timer fires at frame 9, the fifth step came at frame 8, its layout at 10 glides), `ZoomSettleAsWrittenTwoPresses.cfg` (a second press 7 frames after the first, its layout 2 frames later), `ZoomSettleAsWrittenSlow.cfg` (one press, layout 10 frames late) and `ZoomSettleChoiceAsWritten.cfg` (choice's 6-frame settle); fix A, a generation (`ZoomSettleGen.cfg`) passes (18415 distinct states) but `ZoomSettleGenSlow.cfg` exits 12; fix B, comparing the zoom in `on_layout` (`ZoomSettle.cfg`) passes with layouts up to 10 frames late (158291). Only zoom-caused layouts are modelled: a side pane opened inside the 150 ms (which the flag also keeps from gliding) is left out |
| `SharedFlight` | `flight::lead`, `NameFlight`, `twin`, `life` (`src/shell/flight.rs`), `diff_pane` / `file_pane` entrances (`src/shell/diff.rs`, `src/shell/file_view.rs`), `glide_frames`, tab switch | a flight starts only from a view at rest (`StartsAtRest`), never within a pane that stays (`NoFlightWithinPane`), across repositories (`NoFlightAcrossRepos`), under reduced motion (`NoFlightUnderReduce`) or back to a row (`NoReverseToRow`); one per view; nothing is lifted for a view that does not move; every flight ends | 2026-12-17, shared element transitions: `SharedFlight.cfg` (the code) passes (136,472 distinct states, 2 repositories, 2 paths, 5 panes, `Quiesces` under weak fairness); the four `SharedFlight*AsWritten.cfg` (the design before its rules: name left keyed, keys without the repository, a flying view keyed, twins kept under a diff) each exit 12 on the invariant they are named for; `SharedFlightFirstFrame.cfg` (input in the very frame that made a view) exits 12 on `StartsAtRest`: **open finding**, a one-frame window in which a view released at once pairs from its target (nsh unkeys nothing before the commit that pairs); the model assumes input arrives after the frame (`FrameFirst`) |
| `SharedFlightTwins` | `flight::twin` (`src/shell/flight.rs`), `flight_twin` (`src/ui/controls.rs`), the twins of `commit_file` / `details::commit_pane`'s body per commit (`src/shell/details.rs`), `stash_file` (`src/shell/stash.rs`), `changed_row` (`src/shell/insights.rs`), `open_insights` / `close_insights` (`src/store/insights.rs`); nsh-core 0.9.0 `core/shared.rs` (`set_shared_element` pushes a view on `entering` whenever its key is set or changes) | a flight only moves a header's view out of a row, never into a row (`NoFlightIntoTwin`) | 2026-12-17, review of 0.1.24 (uncommitted on `70bf75e`), 2 commits, 2 paths, a stash: `SharedFlightTwins.cfg` (the code as first written) exits 12 (8 distinct states, depth 3; trace: the stash pane shows `a`, Insights opens, the stash twin of `a` is released as Insights' twin of `a` is made, both `open/a`: a twin flies). Checked in the app with a probe hook on twins (scratch copy, `tests/flight.rs`-style headless): Insights open and close each move `open/f.txt` and `open/g.txt` by dx ±675, dy ±485; browsing between two commits that both list f.txt at different rows moves its twin by dy ±28 on every step once the details are read. `SharedFlightTwinsKeyLate.cfg` (a twin keyed from the frame after it is made or re-keyed) passes (52 distinct states): it is the code now (`flight::twin`'s `keyed` signal, with a turn counter so the last re-key wins), and a twin exists only under the pointer or the keyboard's focus. `SharedFlight.tla` keeps one twin set per repository and so did not see it |
| `SharedFlightRekey` | `flight::life(true)` (`next_frame`, `set_timeout(flight_ms() + 60)` setting `rested` and `keyed`) (`src/shell/flight.rs`); nsh-core 0.9.0 `pair_shared_elements` (the move as mount items applied on the main thread, the released view's layout frame as the next move's start) | a lead is never a source while it is still drawn moving (`StartsAtRest`) | 2026-12-17, review of 0.1.24, 20 ms ticks, flight 12, margin 3: `SharedFlightRekey.cfg` (main thread at most 60 ms behind the engine) passes; `SharedFlightRekeyLag.cfg` (100 ms behind) exits 12: re-keyed at 320 ms while drawn at rest only at 340 ms, a Back then starts T8 from the target. `SharedFlight.tla`'s `Settle` folds the two events into one step |
| `ZoomAnchor` | `commit_list`'s effect on `t::z()` (`visible` from `on_viewable_items_change` at `item_visible_threshold: 1.0`, `scroll_to_index(top, 0 %, 0)` in set_timeout(ZERO)) (`src/shell/history.rs`); nsh's list keeping its first visible row on a size change (`core/list.rs` `set_estimated` / `keep_in_place`) | a zoom step keeps the commit at the top of the history at the top (`TopKept`) | 2026-12-04, review of the UI zoom, `Rows = 3`, `MaxSteps = 2`: `ZoomAnchorAsWritten.cfg` (the code) exits 12 (142 distinct states): the top row partly scrolled out, a step scrolls the first row in full view (the next one) to the top; `ZoomAnchor.cfg` (the first row in view with its cut, a suggested fix) passes (3204). Row heights and pixel offsets are abstracted to "cut or not"; the diff's, sidebar's and changes' scrollers (no re-anchor at all) are left out |
| `DiffInset` | `dock::Placement::new` (`geometry`, `place`, `over_diff` memos), `dock::over_diff`, `dock::diff_clearance`, `dock()`'s layout and its pill's `on_layout` (`Placement.width`), repository()'s row `on_layout` (`room`), `when(!prefs.shown, dock)` (`src/shell/dock.rs`, `src/shell/mod.rs`); the `content_inset` bindings in `diff_pane` and the file view (`src/shell/diff.rs`, `src/shell/file_view.rs`) | once the area and the dock have laid out, the diff leaves room under its last line exactly while the dock, where it is drawn, stands over the diff (`ClearWhenSettled`, `NoRoomWhenClear`) | 2026-12-16, diff dock inset 0.1.11 (uncommitted on `8ac7e3d`), windows {16, 24, 40}, panes {4, 10, 30}, zoom {1, 2}, sidebar 4, column 4, margin 1, dock 6: `DiffInset.cfg` (the code) passes (864 distinct states); `DiffInsetAlways.cfg` (0.1.10's constant padding) exits 12 on `NoRoomWhenClear`; `DiffInsetUnzoomed.cfg` exits 12 on `ClearWhenSettled`; `DiffInsetWitness.cfg` exits 12 (a dock clear of the diff is reachable: a pane wide enough that the dock is centred over everything right of the diff); `DiffInsetTransient.cfg` exits 12 on `ClearAlways` for one layout (window widened, the dock measured, `room` not yet: not a finding); `DiffInsetSettings.cfg` exits 12 on `NoRoomWithoutDock` (brief 2.3), `DiffInsetSettingsOff.cfg` passes. Memos are taken to run in the turn their inputs change; the pane's width is taken as set at once; a diff of no width (side_pane's floor) is excluded; scrolling is `DiffZoomEnd`'s 2026-12-17, 0.1.20 (the sidebar's width is the user's, `Placement::new` reads `geometry.width`; `room` is a memo of the row less it): all seven configs exit as before; `DiffInset.cfg` also passes with `Sidebar` = 3, 6 and 8 (scratch copies of the cfg, 864 distinct states each). A drag changing the sidebar while the dock is up is left out: `Sidebar` is a constant |
| `DiffZoomEnd` | `diff_pane`'s effect on `theme::z()` (offset read at the step, `set_scroll_offset(y * zoom / old)` in set_timeout(ZERO)) (`src/shell/diff.rs`); nsh-base 0.9.0 `set_scroll_offset` clamping to `scroll_range_end` (rows + inset - viewport) | a ⌘+ / ⌘- taken at the end of a diff leaves the last line above the dock once it settles (brief section 9) | 2026-12-16, diff dock inset 0.1.11, 10 rows of 2, inset 6, dock reach 4, viewport 16, zoom {2, 4}: `DiffZoomEndAsWritten.cfg` (the code) exits 12 on `ZoomKeepsEnd` (at the end, ⌘+: the offset doubles but the end moves further, the last row lands under the dock / below the view; ⌘- clamps to the end and passes); `DiffZoomEnd.cfg` (keep an offset at the end at the new end) passes (248 distinct states); `DiffZoomEndNoInset.cfg` exits 12 on `EndClear`. Pre-existing in 0.1.10 (the same effect); the file view's diff has no zoom effect and is left out |
| `DiffZoomProbe` | `diff_pane`'s effect on `theme::z()` as of fix round 2 (probe `set_scroll_offset(at + 1)`, read back, `set_scroll_offset(at)`, `zoom_target`, set_timeout(ZERO)) (`src/shell/diff.rs`); nsh-core 0.9.0 render effects before user effects and `Prop::__hold` (the `content_inset` binding over `diff_clearance()` -> `zf`); nsh-base 0.9.0 `follow_props` (rows re-measured), `set_scroll_offset` / `scroll_range_end` | a ⌘+ / ⌘- taken at the end of a diff leaves the last line above the dock once it settles (brief section 9) | 2026-12-16, re-review round 2 of the diff dock inset (0.1.11, uncommitted), same bounds as `DiffZoomEnd`, the order of nsh's `follow_props` and githago's zoom effect left open: `DiffZoomProbe.cfg` (the code) exits 12 on `ZoomKeepsEnd` (433 distinct states; zoom 2 -> 4 at y = 36: the inset binding is at 4 when the probe runs, the probe's end is 48, so 37 is not clamped, at_end is false, the target is 72 against a new end of 88); `DiffZoomProbeAssumed.cfg` passes (494); `DiffZoomProbeReport.cfg` passes (330); `DiffZoomProbeReportNoInset.cfg` exits 12 on `EndClear`. Leaves out the viewport changing with the zoom (toolbars), fractional offsets, and `drop_pending_jump` |
| `DiffZoomReport` | `diff_pane`'s `at_end` (`stored`, set in the `on_scroll` wrapper from `DiffViewEvent::Scroll(offset, content, viewport)`) and its zoom effect on `theme::z()` (`zoom_target`, set_timeout(ZERO)) (`src/shell/diff.rs`); nsh-core 0.9.0 `complete_updates` / `run_effects` (render effects, then user effects; a write in a render effect queues its observers for the next round), `Prop::__hold`; nsh-base 0.9.0 `report_scroll` (user effect over inset, offset, viewport, rows), `follow_props`, `set_scroll_offset` | a ⌘+ / ⌘- taken at the end of a diff leaves the last line above the dock once it settles (`ZoomKeepsEnd`, brief section 9); the stored bool agrees with the view once settled (`AtEndTrue`) | 2026-12-16, re-review round 3 of the diff dock inset (0.1.11, uncommitted), `DiffZoomEnd`'s bounds: `DiffZoomReport.cfg` (the code, the zoom effect in the round before `report_scroll` and `follow_props` see the new inset and font) passes (660 distinct states); `DiffZoomReportAnyOrder.cfg` (the report may run first) exits 12 on `ZoomKeepsEnd`. Leaves out the viewport changing with the zoom (toolbars laid out after the timer), two zoom steps before the ZERO timer fires, and fractional offsets |

All the configurations above were rerun in the rigor review of the safety
batch (uncommitted on `d766067`), with the results each row gives. The
existing models' actions still match the code: `run` delegates to
`run_then`, whose gate is unchanged; `StoreRefresh`'s apply now also lets go
of a gone selection (`SelectionById`, `SelectionDetail`), which it leaves out.

All configurations were rerun again in the rigor review of the Settings
review fixes (uncommitted on `96d7d9d`) with the results each row gives.
`run_then` now has a second path (queued behind a background fetch, started
by the fetch's turn); `UndoRun` leaves that path out (its `Start` is the
later `start`, with `busy` already held), and `AutoFetch` covers it.

In the performance batch (uncommitted on `83d5e90`) all configurations
above were rerun with the results each row gives. What changed under the
existing models: `Store::background_fetch` reads the repository again
only when the refs after the fetch differ from the shown snapshot's
(`git::background_fetch` returns `refs/remotes` and `refs/tags` after it;
`FetchNoReload`); `AutoFetch` leaves that
read out, so its actions still match. `Workspace::save` now runs off the
engine thread in `SettingsSave`'s Serial pattern (see that model's
header). `Store::refresh` reads `Loads.limit` as it starts (`HistoryPage`);
its generations are unchanged (`StoreRefresh`).
| `ShaIndex` | `find::Shas` (`ensure`, `retarget`), `read_index`, `sha_hits` (`src/find.rs`); `prefetch_shas`, `run_search_reading`, `land`, `rerun_search`, `ref_tips` (`src/store/search.rs`); `refresh_focusing`'s apply calling `rerun_search` (`src/store.rs`) | once nothing is loading or searching, a sha query's results were scanned from an index of the repository as it is and read its messages as it is (`SettledFresh`); a ready index is never of another repository state once settled (`ReadyFresh`); a failed build is never handed to a later keystroke (`NoStaleError`) | 2026-12-16, rigor review of searching messages and shas (uncommitted on `d4c418e`). The repository in states {1, 2, 3}, `MaxGen = 4`, `MaxBuilds = 3`, `MaxChanges = 3`: `ShaIndex.cfg` (suggested fix) passes (346544 distinct states); `ShaIndexForward.cfg` (the code, changes only forward, every HEAD seen by `ref_tips`) passes (64987); `ShaIndexAsWritten.cfg` and `ShaIndexAsWrittenPrint.cfg` (the code) exit 12 on `ReadyFresh`, `ShaIndexAsWrittenShown.cfg` on `SettledFresh` (a checkout between two branches whose tips are past the history's loaded rows: `ref_tips` is unchanged, `retarget` keeps the old index, the rerun scans it); `ShaIndexAsWrittenAba.cfg` exits 12 on `ReadyFresh` (a build reads git between a commit and its reset; the one read applied is of the reset, `retarget` sees the old tips and keeps the build); mutations `ShaIndexNoEpoch.cfg` (no epoch check) exit 12 on `ReadyFresh`, `ShaIndexKeepFailed.cfg` on `NoStaleError`. One branch scope, one slot; the prefetch is folded into a run's `Ensure`; a stopped run is dropped at once (its generation keeps it off, see `HistorySearch`); paging over `Results.ids`, the author filter and `count` are left out. `HistorySearch`, `HistoryKeyStep`, `HistoryPage` rerun unchanged with the same results (2106, 1133, 1255 distinct states; every mutation 12): builds are not runs and a run's generation guard is unchanged | 2026-12-16, 0.1.17 (search without scopes, uncommitted on `0e8d953`): `MsgRead` now sets `msg = r.idx` (the walks are `rev-list --stdin` over `Tips::of_scope`, so they read the index's state) and stands for the message, author and path walks; `ExactLand` (a full id found in the index, no walk) is the same step under another name, so it adds no behaviour. Same bounds: `ShaIndex.cfg` passes (247720 distinct states, fewer since `msg` now follows `idx`), `ShaIndexForward.cfg` passes (56170), the six `AsWritten*`/mutation configs exit 12 as listed. `SettledFresh`'s `shown.msg = repo` is now implied by `shown.idx = repo`. `sha_hits` above is now `Hits::walk` (`src/find.rs`).
| `SearchMerge` | `Hits::begin` / `walk` / `finish` / `first` / `merged` / `all`, `search_first` (`src/find.rs`) | the first page of a text search is the start of the whole list `Hits::all` lands: no hit is found later above its last row, and a page that says it is whole is (`FirstFinal`); `first` returns (`FirstReturns`) | 2026-12-16, 0.1.17 search without scopes (uncommitted on `0e8d953`). `N = 4` index positions, `Rows = 2`, every split of hits among the message, author, path and id halves, author chip on and off: `SearchMerge.cfg` passes (49622888 distinct states); `SearchMergeLive.cfg` (`N = 3`, fairness) passes (1095656); `SearchMergePathBound.cfg`, `SearchMergeUnbounded.cfg` and `SearchMergeUnordered.cfg` exit 12 on `FirstFinal`. Assumes the message and author walks print a subsequence of the index's order (checked on crepe: `--grep=cache`, `--grep=a`, `--author=ben`, `--author=e` and the `package.json` path walk all are). A chunk of several ids is several `WalkRead`s with no look in between; `first` looking at any state is a superset of its 20 ms / version wake-ups. Leaves out stop, errors other than the path's refusal (see `SearchIds`), and the index changing under a run (see `ShaIndex`) |
| `SearchIds` | `run_search_reading`, `land`, `land_ids`, `fail_ids`, `search_page`, `Search::next`, `close_search` (`src/store/search.rs`); `Hits::all`, `search_next` (`src/find.rs`) | once nothing is in flight the list's end is not left waiting on `want_page` (`EndNotStuck`); an id list is only applied to results of its own generation (`IdsOfShown`) | 2026-12-16, 0.1.17. `MaxGen = 4`: `SearchIds.cfg` passes (12937 distinct states); `SearchIdsNoShown.cfg` passes too (only a newer generation changes `shown`, so `is_newest` implies the shown check); `SearchIdsDropFail.cfg` (0.1.13's `if let Ok(Ok(ids))`) and `SearchIdsKeepWant.cfg` exit 12 on `EndNotStuck`. Pages are not counted (see `HistorySearch`, `HistoryKeyStep`); a page read of an older generation is dropped at `next` |
| `SearchStop` | `Hits::begin` (one `Stop` to every walk), `git_stream`'s `Stopping.group` (`src/git.rs`), `Stop::stop` / `child` | once a run is stopped, none of its git processes runs on unsignalled (`StoppedEnds`; `HistorySearch`'s `BoundedRunning` at the process level) | 2026-12-16, 0.1.17. Three walks: `SearchStop.cfg` (each under `stop.child()`) passes (54 distinct states); `SearchStopAsWritten.cfg` (the code) exits 12: the message walk spawns, the author walk overwrites the one group slot, `Stop::stop` terminates the author walk only. Confirmed on crepe with a scratch test (query `e`, stop 40 ms in): 3 walks before, 2 still running 30 ms after | 2026-12-16, round 2: `Hits::begin` now gives the id filter and each walk `stop.child()`. `SearchStop.cfg` (now the code) passes (54 distinct states); `SearchStopAsWritten.cfg` (now the mutation: the round-1 shared `Stop`) exits 12. Scratch test on crepe (copy, `e`/`a`/`zzqq` x5, stop 40 ms in, this process's `rev-list` children counted 50 ms later): 3 before, 0 after, every run. The model stops parent and children in one step; the code stops the children after releasing the parent's lock, and a walk that spawns in that window is still recorded in its child's slot and terminated by `child.stop()` |
| `ColumnEdgeHot` | `ColumnEdges` (`hovered`, `dragging`, `grab`/`drag`/`drop`, `wire`), `col_resize_handle`, `col_resize_strip`, `column_edges` and its `when(shows == Commits && load_error.is_none())` in `history` (`src/shell/history.rs`); nsh's hover (`set_hovered`, leaves before enters; `removed`: a removed view leaves the hover without a leave) and responder (`responder_event` finds no element for a removed node: no release, no terminate) | a header grip is lit only while the pointer is on its edge or its drag is held (`GripTruthful`); once no button is down the widths on screen are the saved ones (`DropSaves`) | 2026-12-17, rigor review of resizing columns from the history body (0.1.19, uncommitted on `a26ca81`). `Edges = {refs, graph}`, `MaxMoves = 2`: `ColumnEdgeHotAsWritten.cfg` (the code) exits 12 on `GripTruthful` (13 distinct states: the pointer rests on a strip, a background read fails, the overlay goes, `hovered` stays); `ColumnEdgeHotAsWrittenSave.cfg` exits 12 on `DropSaves` (74: a strip drag held while the overlay goes is never dropped); `ColumnEdgeHot.cfg` (suggested fix) passes (114); `ColumnEdgeHotHoverOnly.cfg` exits 12 on `DropSaves`. Confirmed headless in a scratch copy (`probe_failed_read_mid_drag`: `.git/HEAD` broken during `drag_and_hold` on `col-body-edge-refs`: commits still shown, strips gone, `refs` never saved). Leaves out: hover moves while the button is down, the double-click reset, a third edge, the debug scene's held hover 2026-12-17, round 2: the overlay is gated on `shows == Commits` only and `column_edges` registers `cleanup(edges.strips_gone())` (hover from a strip cleared, a strip's drag dropped and saved): the code is now the `cleanup` mode. `ColumnEdgeHot.cfg` passes, the three must-fail configs exit 12. The model's `Unmount` still includes a failed read, which no longer unmounts the overlay (a superset; the remaining path is a search that lands with no match). The header comment's `load_error.is_none()` gate is stale |
| `StripWheel` | `col_resize_strip`'s `on_wheel` (`scrolled.get()`, `list.scroll_to_offset`), `commit_list`'s `on_scroll` (`scrolled.replace`), `scrolled` living in `history()` across `commit_list` remounts (`src/shell/history.rs`); nsh: one platform-to-engine channel for wheels and scroll reports (nsh-engine `Message::Scroll`), ScrollTo applied in a later batch, the offset reported at the next frame (nsh-platform-macos `scroll.rs` `report`) | once nothing is in flight, the list is where the user's wheels put it, over a strip as beside one (`Follows`) | 2026-12-17, same review. `MaxWheels = 3`, `MaxRemounts = 1`: `StripWheelAsWritten.cfg` (the code) exits 12 (105 distinct states: the list scrolled, a search with no match then cleared mounts it anew at the top, a wheel over a strip jumps back to the old offset; confirmed headless: a 10 pt wheel over the graph strip moved the remounted list 250 pt, 10 pt on a fresh one); `StripWheelAsWrittenInFlight.cfg` (`MaxRemounts = 0`) exits 12 (two strip wheels reach the engine before the first one's report: the second aims from the stale offset, one step is lost; model only, not reproduced headless, which reports at once); `StripWheel.cfg` (suggested fix) passes (202); both fix mutations exit 12. Offsets are row steps, no clamping, one direction; a beside gesture is atomic (nsh latches a gesture to one view). The fix's hold is assumed to outlast the round trip (`Settle` only at rest) 2026-12-17, round 2: the code aims from its last target, holds reports for `WHEEL_HOLD` (250 ms) after the last strip wheel and resets `scrolled` when `commit_list` mounts. `StripWheel.cfg` passes, the four must-fail configs exit 12. The model's `Settle` resyncs (`known' = pos`); the code's timer only clears `holding`, and the model lets nothing else move the list during the hold: see `StripWheelHold` |
| `StripWheelHold` | round 2's hold: `col_resize_strip`'s `on_wheel` (`ListScroll { offset: to, holding: true, wheels }`, the `WHEEL_HOLD` timer that sets `holding = false`), `commit_list`'s `on_scroll` (`offset` kept while `holding`) (`src/shell/history.rs`); nsh as in `StripWheel`, plus `WHEEL_LATCH` (200 ms, nsh-core `input.rs` `latch_holds`) < `WHEEL_HOLD` | `Follows`, with moves beside the strip (a notch after the latch ran out, a new trackpad gesture, a key step's `scroll_to_index`) during the hold | 2026-12-17, round 2 of the same review. `MaxMoves = 4`: `StripWheelHoldAsWritten.cfg` (the code) exits 12 (353 distinct states: a strip wheel lands at 1; a move beside takes the list to 2 and its report is dropped while holding; a strip wheel aims from 1 and sends 2: the list stays at 2 for 3 asked); `StripWheelHoldResyncOnly.cfg` (timer lets go onto the latest report) exits 12 (a second strip wheel within the hold still aims from the stale target); `StripWheelHold.cfg` (hold ends on the report of the last target, timer resyncs) passes; `StripWheelHoldNoHold.cfg` exits 12. Leaves out: a native step overwritten by a ScrollTo still in the batch or landing in the same frame, a strip wheel within one frame of a move beside, clamping at the ends, remounts (see `StripWheel`), the `wheels` counter reset on mount 2026-12-17, round 3: the code records `reported` on every report, ends the hold on a report within 0.5 pt of the target (`landed`) and its timer sets `offset = reported`: the code is now the `land` mode. `StripWheelHold.cfg` passes, the three must-fail configs exit 12. What it still leaves out: see `StripWheelHoldFrame` |
| `StripWheelHoldFrame` | round 3's hold (`landed` in `commit_list`'s `on_scroll`, the `WHEEL_HOLD` timer's `offset = reported`), plus the `reveal` effect's `list.scroll_to_index` for a key step (`src/shell/history.rs`); nsh: wheels, keys and reports on one channel, ScrollTo and scroll_to_index applied in order, one coalesced report per frame | `Follows`, with a key step whose scroll lands in the same frame as a strip's ScrollTo | 2026-12-17, round 3 of the same review. `MaxMoves = 3`: `StripWheelHoldFrameAsWritten.cfg` (the code) exits 12 (280 distinct states: a strip wheel sends ScrollTo(1) and holds; ↓ past the view sends scroll_to_index; both land before the frame, which reports 2 only; 2 is not the target, so the hold stays and `offset` stays 1; a strip wheel inside the hold aims at 2: the list stays at 2 for 3 asked); `StripWheelHoldFrame.cfg` (the reveal effect ends the hold before it scrolls) passes (264; 969 at `MaxMoves = 4`). Model only: headless reports at once. Leaves out: a strip wheel while a key's step is still unreported (an absolute ScrollTo overwrites any relative move in flight, hold or no hold), a smooth reveal, a trackpad gesture beside within one frame of a strip notch, clamping |

| `RepoAccent` | `App()`'s `install_repo_accent` of `tabs.active.and_then(\|i\| tabs.repos.get(i))` (`src/lib.rs`), `Workspace::new`'s `active` (that index or the first tab, `src/workspace.rs`), `window()`'s `installed` cache, `install`, `show` (batched with `shown.set`), the `active` effect's deferred show and the `install(accent_of(shown))` effect (`src/shell/mod.rs`), `Prefs::accent_of` / `accent_for` / `set_repo_accent` (`src/prefs.rs`) | once the window is up, the app's accent and the sidebar's wash are the colour of the repository whose pane is shown (`TokensFollowShown`); with no switch pending that pane is the rail's tab (`SettledOnActive`) | 2026-12-17, rigor review of 0.1.20 per-repository accent and sidebar width (uncommitted on `6f677a2`). Repos {alpha, beta, gamma} (Auto violet, sky, sand), picks {Auto, teal, violet}, one pick per repo to start: `RepoAccentAsWritten.cfg` (the code, gamma's folder gone, saved index 2 of [alpha, beta, gamma]) exits 12 (9 distinct states: App installs Blue, window() caches alpha's violet, `install` sees no change); `RepoAccentPresent.cfg` passes (1331), `RepoAccentPresentReduced.cfg` passes (359), `RepoAccent.cfg` and `RepoAccentMount.cfg` (fixes) pass (305 each); `RepoAccentUnbatched.cfg` and `RepoAccentNoPickEffect.cfg` exit 12. Confirmed headless in a scratch copy (`launch_accent_probe`: workspace.json [alpha, beta-gone], active 1, light: alpha's mark violet `#7650e0`, the sidebar's wash Blue's `#f4f8ff`, not violet's `#f8f7ff`, still after 2 s). Leaves out: time (the colour fade, A17), the debug scene's forced accent, Settings open over the pane, the palette's and Settings' marks (each reads its own repository's accent, tracked) |
| `SidebarEdge` | `sidebar::Geometry` (`live`, `shown`; the window's), `Edge::wire` (grant, move, release, terminate, the double-click's `on_press`), `Edge::end`, `Edge::nudge` / `stop` (`src/shell/sidebar.rs`); `repository()` making the edge per shown pane (`src/shell/mod.rs`); nsh 0.9's `responder_event` (core/touch.rs) finding the responder by (node, host) | once no button is down, the sidebar shows the saved width (`DropSaves`); the saved width stays within MIN..MAX (`InBounds`) | 2026-12-17, same review. Widths 1..3 (default 2), `MaxSteps = 7`: `SidebarEdge.cfg` (the code) passes (586 distinct states); `SidebarEdgeNoReach.cfg` exits 12 (51: grant, the pane goes, release reaches nothing, `live` stays); `SidebarEdgeCleanup.cfg` passes (387); `SidebarEdgeNoClear.cfg` exits 12. Checked headless in a scratch copy (`edge_stuck_probe`, probe lines in `end` / grant / release): `drag_and_hold` +80 on alpha, `mod+2`, drop on beta: `release` and `end` ran on the gone Edge (`from` read as 0), 316 saved; ← / → then moved what is shown. Leaves out: zoom or window size changing mid-drag, the glide, hover and the pill (the Edge, with its `hovered`, goes with the pane) |
| `KeymapReload` | `Prefs::edit_keymap`, `save_keymap` (`keymap_saving` / `keymap_dirty` loop, `keymap_seen` set only after the last iteration), `watch_keymap` (2 s interval, `keymap_saving` checked before the spawn and after the `blocking` read), `apply_read` (`src/prefs.rs`); `keymap::read`, `keymap::save` (temp file, rename) (`src/keymap.rs`); `Ctl::record` / `remove` / `reset` / `replace` (`src/shell/shortcuts.rs`) | with no hand edit, the keys in use are the ones the user last recorded: a recorded key never goes back on its own (`NoRevert`); a hand edit is never written over before it is read (`HandEditKept`) | 2026-12-17, rigor review of rebindable shortcuts 0.1.22 (uncommitted on `5d64ffb`), `MaxEdits = 3`, two readers, disk failures: `KeymapReloadAsWritten.cfg` (the code) exits 12 on `NoRevert` in 238 distinct states (a watcher read takes the old text, the user records a key, its save writes and finishes, the read's task then finds no save running and applies the old text: the key just recorded reverts, until the next poll reads the file again); `KeymapReloadGenOnly.cfg` exits 12 on `NoRevert` too (two quick edits: the first write succeeds but the loop `continue`s without setting `keymap_seen`, the second write fails; the next poll reads the first write's text, which differs from `keymap_seen`, and applies it: the newest change is lost in memory and the `SaveFailed` note is replaced); `KeymapReloadSeenOnly.cfg` exits 12; `KeymapReload.cfg` (both fixes) passes (7918 distinct states). `KeymapReloadHand.cfg` exits 12 on `HandEditKept` with or without the fixes (last writer wins: a hand edit saved within 2 s before a recorded key is overwritten). Reads and writes are one step (the save renames a temp file); the broken-file `.bak` move, a deleted file and a non-UTF-8 file (read as `Missing`) are left out 2026-12-17, round 2: `edit_keymap` bumps `keymap_gen`, `watch_keymap` takes it at the spawn and drops a read when it changed (or a save runs); the save loop sets `keymap_seen` from every successful write: the code is now `Gen = TRUE, SeenEach = TRUE`. `KeymapReload.cfg` passes; `KeymapReloadAsWritten`, `GenOnly`, `SeenOnly` exit 12; `KeymapReloadHand.cfg` still exits 12 (minor, unchanged) |
| `KeyBindOrder` | `keys::bind` (an effect on `prefs.keymap` and `prefs.recording` that remakes every key) used by `commit_list` (`src/shell/history.rs`); FILE HISTORY's list `on_key_with("down", for_focus)` in an effect on `focused` (`src/shell/file_view.rs`); the history kept mounted under the file view (`src/shell/mod.rs`); nsh 0.9 `Keymap::find_with` (the newest eligible binding takes the key, whatever its handler does) | while FILE HISTORY's list has the keyboard, ↓ moves its selection (`FileArrowsWork`) | 2026-12-17, rigor review of rebindable shortcuts 0.1.22 (uncommitted on `5d64ffb`), 2 reloads, 2 recordings: `KeyBindOrderAsWritten.cfg` (the code) exits 12 on `FileArrowsWork` in 15 distinct states (File History opens and takes the keyboard; a hand edit of keymap.json is applied by the watcher; `keys::bind` remakes the history's ↓ newest; ↓ goes to the history, whose `browsing()` is false: nothing moves until the list loses and regains the keyboard); `KeyBindOrderNoReload.cfg` (recording only) passes (19): recording needs the keyboard in Settings, and coming back re-makes the file view's binding; `KeyBindOrder.cfg` (the history's bindings made only while browsing) passes (57). One key (↓) stands for every history key the file view also binds (↑, Page Up/Down, Home, End, Return). Not reproduced headless: a scratch test could not get ↓ to the file view on 0.1.21 either (harness, not the code). The same remaking reorders `HistoryDropStash` and `DiffDiscard` (both ⌘⌫, both through `keys::bind`) by nsh's effect queue order, which swap-remove unlinking (`reactive.rs` `unlink_sources`) can change after any rerun; not modelled 2026-12-17, round 2: `keys::bind_while` with `commit_list`'s tracked `live` (no Settings, prompt, diff, file view, palette): the code is now `Gate = TRUE` (the code also drops H in Settings, which the model does not; no effect on the property). `KeyBindOrder.cfg` passes (57), `KeyBindOrderAsWritten.cfg` exits 12, `KeyBindOrderNoReload.cfg` passes. `HistoryDropStash` is no longer live with a diff open, so the ⌘⌫ order against `DiffDiscard` no longer matters. The same remaking still beats the file lists beside the history: see `KeyBindList` |
| `KeyBindList` | `keys::bind_while` (effect on `prefs.keymap`, `prefs.recording` and `live`) for `HistoryNext` etc. in `commit_list` (`src/shell/history.rs`), whose handler acts on `browsing()`; `file_list` -> `step_keys` (`on_key_with("down"/"up", for_focus)` in an effect on the list's `focused`) used by the details, the changes and a stash row (`src/shell/details.rs`, `changes.rs`, `stash.rs`); nsh 0.9 `Keymap::find_with` (newest eligible wins; ↓ is not a control press) | while a row of a file list has the keyboard, ↓ moves to the next file and does not change the selected commit (`ListArrowsWork`) | 2026-12-17, round 2 of the rigor review of rebindable shortcuts 0.1.22. 2 reloads, 2 palette covers: `KeyBindListAsWritten.cfg` (the code, reloads only) exits 12 in 8 distinct states (a details file row takes the keyboard, L newest; a hand edit is applied, `bind_while` remakes H newest (`live` is true: nothing covers the history); ↓ goes to H, `browsing()` is true, `step_selection(1)` moves to the next commit and the details' files change under the keyboard); `KeyBindListNoReload.cfg` exits 12 (palette closes after the row got the keyboard back; this ordering is not confirmed against nsh); `KeyBindList.cfg` (H not live while a file list has the keyboard) passes (30). Before 0.1.22 H was made once in `commit_list`'s body, so it was always older than L. Model only, not reproduced headless. Leaves out ↑ (same path), Return/Space on a row (control presses), the sidebar's own row keys (element handlers) |
| `KeyBindCount` | `details::hold_keyboard` (`lists += 1` with a `cleanup` taking 1 off) in the effects of `file_list` and `tree_list` on `focused` (`on_focus_in` / `on_focus_out` of the list's container) (`src/shell/details.rs`); `Focusing.lists` (`src/store.rs`); `commit_list`'s `live` (`lists == 0`) for `keys::bind_while` (`src/shell/history.rs`, `src/shell/keys.rs`); nsh 0.9 `find_with` (newest eligible wins, for_focus only in its owner) | while a file row has the keyboard ↓ goes to its list (`ListArrowsWork`); once nothing covers the history and no list has the keyboard, the history's ↓ is bound (`HistoryKeysWork`); settled, `lists` is the number of counted lists with the keyboard (`CountExact`) | 2026-12-17, round 3 of the rigor review of rebindable shortcuts 0.1.22. Two lists, 4 keyboard moves (history, none, either list), 2 reloads, 1 palette cover; the focus-out and focus-in of one move delivered in either order with effects run between them; a key handled only once all have run. `KeyBindCount.cfg` (the code) passes (9290 distinct states); `KeyBindCountAsWritten.cfg` (round 2: `live` does not read `lists`) exits 12 on `ListArrowsWork`; `KeyBindCountOneList.cfg` (one list without `hold_keyboard`) exits 12 on `ListArrowsWork`; `KeyBindCountNoCleanup.cfg` exits 12 on `HistoryKeysWork` (the count never drops, the history's keys stay unbound). Relies on nsh firing `on_focus_out` when the focused row is removed or the focus goes to none (documented in nsh-core 0.9 `ElementRef::on_focus_out`); nested file lists, ↑ and the other history keys (same path) are left out |
| `ChecksAhead` | `Asking::want` / `want_ahead` (new) / `take` / `finish` / `refresh` / `keep`, `Store::prefetch_rows` (new), `ask_for`, `ask_checks`'s task (`again`), `refresh_checks` (src/store/hubbing.rs); `commit_list`'s `on_prefetch` and the in_view effect (src/shell/history.rs) | the rows ahead never delay the rows in view inside a batch (`InViewFirst`); nothing is asked once `gh` failed until a refresh (`QuietSilent`); once nothing is queued or in flight and not quiet, every row in view has its checks (`Covered`) | 2026-12-17, nsh 0.10 migration (0.1.30, uncommitted on `3f19cd6`). `N = 3` ids, `Batch = 2`, `MaxGen = 2`, queues bounded at 3: `ChecksAhead.cfg` passes (7,000,275 distinct states, 21 s with `-workers auto`); `ChecksAheadAheadFirst.cfg` and `ChecksAheadNoQuietGuard.cfg` exit 12. `NoDup` exits 12 on both 0.1.30 and 0.1.29 (`ChecksAheadDupBefore.cfg`): a batch's `keep` lets go of a queued id that a search unlisted, and listing it again queues it a second time; a commit's checks are asked twice, harmless. Leaves out: `Warm` (portraits: set semantics, covered by `each_portrait_is_warmed_once`), `on_github` (assumed true), the slug lookup, the time a batch takes (an ahead-only batch in flight makes rows scrolled into view meanwhile wait one batch: by design, not modelled as a promise), `want_checks_of` |
| `MouseBackPress` | `MouseBack::press` and the Back `repository()` registers (src/shell/mod.rs), `prefs.close` (src/prefs.rs), Settings' `prompt_layer(repo.store, ..)` and the repository's `prompt_layer(store, .., !prefs.shown)` (src/shell/settings.rs, src/shell/mod.rs), `prefs.recording` (src/shell/shortcuts.rs) | a press of the mouse's Back with a dialog up, or while a shortcut records, changes nothing (`DialogStays`; docs/design/nsh-0.10.md 4.1's table, dialog first) | 2026-12-17, 0.1.30: `MouseBackPressAsWritten.cfg` (the code) exits 12 (160 distinct states: Settings shown, Add remote… opens its dialog, Back closes Settings and the dialog is left over the repository pane); `MouseBackPress.cfg` (suggested fix) passes; both mutations exit 12. Confirmed headless (see the finding). Booleans only; leaves out the palette and Clone dialog layering (checked first in the code), a dialog's exit (`PromptMotion::leaving`, which Escape waits for and Back does not), the custom-accent popover |
| `MouseBackSlot` | `MouseBack::set` / `clear` (token = the slot's + 1), `repository()`'s `set` and `cleanup(clear(token))` (src/shell/mod.rs); `window()`'s `dynamic` over `shown` (one pane at a time, the old disposed and the new made in one run) | the Back the window calls is the shown pane's (`ShownHeard`) and never a disposed one's (`NoDeadBack`) | 2026-12-17, 0.1.30, `Panes = 4`: `MouseBackSlot.cfg` (the code, both orders within a run, the last tab closed) passes (302 distinct states); `MouseBackSlotOverlap.cfg` exits 12 (pane 1 then 2 made; 2 disposed, the slot empties; 3 made gets token 1 again; 1's late cleanup clears 3's Back): not reachable while a pane never outlives its successor's making, as with today's single `dynamic` and no exit motion; `MouseBackSlotCounter.cfg` (a counter) passes |
| `StripBottom` | `col_resize_strip`'s `on_wheel` (`top` from `ListScroll.content`/`viewport`), `commit_list`'s `on_content_size_change` and `on_layout` (new), `on_scroll` (src/shell/history.rs); `Store::load_more` | a strip wheel down goes as far as one beside the strip (`NoShort`); once the list has reported its size, the strip's aim is not past the bottom (`NoStuckPast`, A8f) | 2026-12-17, 0.1.30, `P = 3`, `MaxPages = 2`: the code passes `NoStuckPast` (24 distinct states) and exits 12 on `NoShort` (`StripBottomShort.cfg`: a page lands, a strip wheel before its size report is clamped to the old bottom, a step lost); 0.1.29 is the reverse (`StripBottomBefore.cfg` exits 12, A8f); the suggested `rowsClamp` passes both. Leaves out: the hold (see `StripWheelHold`), shrinking content (a search narrowing), the viewport changing |
| `SidebarTabFocus` | `sidebar`'s `show` (reads `within`, sets `SidebarState.tab`, bumps `focus_tab`), `within` (`panels.on_focus_in` / `on_focus_out`), the `FilterBranches` binding (`filter_wanted`) and the Branches field's `on_layout` (`src/shell/sidebar.rs`); `sidebar_tabs`' `at` effect (`src/ui/controls.rs`); nsh's `drop_focus` (a hidden view's keyboard goes to the window's root) and `Core::commit` / `deliver_events` | once a turn is committed the keyboard is never on a hidden field or panel, nor dropped to the root (`NeverHidden`); ⌥⌘F's wish puts the caret in the Branches field only for the show it caused (`NoStaleFilter`) | 2026-12-21, sidebar tabs 0.1.39 (uncommitted on `ebd13c3`), tabs B and W, MaxEv = 2: `SidebarTabFocusAsWritten.cfg` (the code) exits 12 on `NeverHidden` (24 distinct states: caret in Filter branches, ⌥⌘2, the field hides, the keyboard drops to the root); `SidebarTabFocusNoHeld.cfg` (mutation) exits 12; `SidebarTabFocusBatch.cfg` exits 12 on `NoStaleFilter` (105) and `SidebarTabFocusLate.cfg` too (160); `SidebarTabFocus.cfg` (fix: `FieldHeld`, `ClearWish`) passes (52), `SidebarTabFocusBatchClear.cfg` (97) and `SidebarTabFocusLateClear.cfg` (174) pass. Checked headless in a scratch copy (`probe_tabs`). Leaves out: a click and a key in one turn under `Batch` (then `within` is a turn old and no `within`-based fix holds: only a focus query at `show` time would), Settings shown, the Stashes drop path (`StashDropFocus`), the strip's own ←/→ (they focus the tab, which is shown). 2026-12-21 round 2: the code now has `within` = `in_panels || in_fields` (a second ref on the filter row) and `show` clears `filter_wanted`, i.e. `FieldHeld` and `ClearWish`: `SidebarTabFocus.cfg` (now the code) passes (52), `AsWritten`/`NoHeld`/`Batch`/`Late` (round 1 and mutations) still exit 12, `BatchClear` (97) and `LateClear` (174) pass. `tests/sidebar_tabs.rs` `a_tab_chosen_from_a_field_takes_the_keyboard` fails with `held` = `in_panels` only (scratch copy) |
| `StashDropFocus` | `Store::stash_op_focusing` (`at` from `snapshot.stashes`), `refresh_focusing`'s `RowFocus::Stash(at)` (`src/store.rs`); `stash_list`'s effect (`at_or_last(&keys, at)` on the filtered `stashes`, else `focus_tab`) (`src/shell/sidebar.rs`); `local_rows`' `LocalAt` rule for comparison | after a Drop or Pop the keyboard lands on the stash the user saw right after the dropped one if still shown, else the last shown, else the Stashes tab (`NextShown`) | 2026-12-21, sidebar tabs 0.1.39, N = 4, MaxDrops = 2, every filter (SUBSET of ids): `StashDropFocusAsWritten.cfg` (the code) exits 12 in 3 states (74 distinct): stashes 1 2 3 4, the filter shows 2 3 4, drop 2 (`at` = 1), keys after = 3 4, keys[1] = 4, not 3; `StashDropFocusSkip.cfg` passes (176); `StashDropFocusSkipPush.cfg` exits 12 (a push elsewhere shifts `at`); `StashDropFocus.cfg` (by id, MaxPush = 1) passes (928). With every stash shown and no push, the code is 0.1.38's and right. Leaves out: the filter changing while the drop runs, Pop's conflict path (the stash stays). 2026-12-21 round 2: `stash_list` now walks `narrow().stashes` from `at` and takes the first id the filter shows, else the last shown: `Mode = "skip"`. `StashDropFocusSkip.cfg` (now the code) passes (176); `StashDropFocusSkipPush.cfg` still exits 12 (open, minor); `StashDropFocusAsWritten.cfg` (round 1) exits 12. `a_drop_under_a_filter_focuses_the_next_stash_shown` fails with the round-1 `keys.get(at)` rule (scratch copy) |
| `FileText` | `Store::follow_text` / `read_text`, `Inspect::reset_text` (from `open_file`, `switch_file`), `retry_file`'s clear, `text_stale`, `set_file_display`'s `keep_line`, `read_file_log`'s first selection (`src/store/inspect.rs`); `file_view::file_body`'s `dynamic` over `Inspect.text` and `Inspect.text_of` (PartialEq `signal`s; `text_key` is a `Stored`, untracked), its `at()` taken in the code-view arm only, `code_view`'s top-line probe, the file view's `shown` effect (`src/shell/file_view.rs`) | the File body never draws another file's text (`OwnFile`); with File shown on a selected row and no current read in flight, `Inspect.text` is the open file at that row, the work tree as it is now for the work in progress, or a failure (`Settles`), and the body draws it, not the skeleton (`Shows`); while File stays shown the code view is not built again on the same text by something the user did not do to it: a FILE HISTORY page or re-read, a refresh, a landing (`KeepsPlace`, the user's scroll; checked on every step, the user's own included); a line noted for the next code view (a step, a display switch, a save) is still noted when that view is built (`KeepsLine`) | 2026-12-24, brought in line with 0.1.44 (`be69186`) and 0.1.45 (the skeleton arm tracks `Inspect.text_asked`; first written for the 0.1.43 rigor review on `394658f`). Files f, g, commits r1, r2 and the work tree, `MaxWv = 1`, `MaxSteps = 5`. `FileText.cfg` (the code, `KeyWakes = TRUE`) passes `OwnFile`, `Settles`, `Shows`, `KeepsPlace`, `KeepsLine` (303,062 distinct states; at `MaxSteps` 6: 2,258,650, and 7: 16,262,168); `FileTextShows.cfg` (0.1.44) exits 12 on `Shows` (see the resolved finding); `FileTextAsWritten.cfg` (0.1.43) exits 12 on `OwnFile`; `FileTextAsWrittenKeyGuard.cfg` (`k.is_some()` guard) exits 12 on `OwnFile`; `FileTextAsWrittenPlace.cfg` (0.1.43) and `FileTextNever.cfg` (Never signal under the code's guard) exit 12 on `KeepsPlace`; `FileTextTakeAny.cfg` exits 12 on `KeepsLine`; `FileTextNoGen.cfg` exits 12 on `Settles`. Effects run in the same turn as the change that moves them; on a display or lens switch the body is built after `follow_text` (`shown` is set by a user effect), on another file before it (the same result: Loading either way); reads land in any order or fail. `top()` is taken to read a line exactly when a code view is drawn or the History lens shows Diff or Full. Leaves out: `text_forced` (Show anyway), Markdown Rendered / Source, Binary / Missing / Empty / large notices (all drawn as a code view here), the line's value (only whether one is noted: the pixel offset and where a Diff/Full view puts the line are checked by `tests/file_display.rs`), a FILE HISTORY read that fails with no row (see the finding: the model's first list read always selects a row), renames (the path read is the open file's) |
| `DiffFull` | `Store::follow_diff`'s computed `args` with `reads_whole_file` and its effect, `diff_options::still_asked` (`src/store.rs`, `src/store/inspect.rs`); the file view's History body and the diff panel after Back | once no diff read is in flight the patch shown has the context now asked: the whole file under Full, hunks in Diff and in the diff panel after Back (`ShapeSettles`); and is the source now as the disk is now (`Settles`) | 2026-12-24, rigor review of the file display 0.1.43, sources a, b, `MaxSteps = 6`: `DiffFull.cfg` (the code, `MaxWv = 1`) passes `ShapeSettles` (13,073 distinct states); `DiffFullNoRefresh.cfg` passes both (1,871); `DiffFullSourceOnly.cfg` (mutation) exits 12; `DiffFullSettles.cfg` (the code) exits 12 on `Settles`: two refresh reads of the same source and args land out of order, the older applied last (`still_asked` cannot tell them apart; from before 0.1.43, see the finding). Leaves out: Full's first-change scroll (`want`), the large-diff hold, images |
| `TagDelete` | `tag_menu::confirm_delete` (facts and `remote_tag` read at the menu), `Store::delete_tag` in run_then: `TagOp::Delete` (`git update-ref -d <ref> <oid>`), then `TagOp::DeleteRemote` (`git push --force-with-lease=refs/tags/<name>:<oid> --delete`) (`src/store.rs`, `src/git.rs`, `src/shell/tag_menu.rs`); outside `git tag -f` here or on the remote | "Nothing was deleted" is true when shown (HonestError); "Delete here and on <remote>" deletes there only the tag being deleted here (RemoteOnlyItsOwn) | 2026-12-28, 0.1.46 tag menu (uncommitted on `d3b193b`), MaxOutside = 2, remote starting at the same tag, another, or none: `TagDelete.cfg` (suggested fix) passes (129 distinct states); `TagDeleteAsWritten.cfg` exits 12 on HonestError, `TagDeleteAsWrittenOther.cfg` exits 12 on RemoteOnlyItsOwn, `TagDeleteNoLease.cfg` exits 12. Re-review round 2 (same day): `LocalFirst = TRUE, Lease = TRUE` is now the code; `TagDelete.cfg` passes, `TagDeleteAsWritten.cfg` / `TagDeleteAsWrittenOther.cfg` (round 1 code) and `TagDeleteNoLease.cfg` (mutation) still exit 12. The model lets a lease against an absent remote tag succeed or be refused; git refuses it ("stale info", checked in a scratch repo), which the refusal branch covers. Left out: the alert's wait (folded into the outside moves), several remotes (only the push remote is offered), the undo step's later travel (TagUndo), the error bar's wording beyond its claim |
| `RemoteTagsCache` | `Store::warm_remote_tags` / `reread_remote_tags` / `read_remote_tags` (`ls-remote` on a blocking thread, outside the gate, `by_remote` replaced on landing, `again`), `note_remote_tag` after `delete_tag` / `push_tag` (`src/store.rs`); read by `tag_menu::push_items` and `confirm_delete` | with githago's own push or delete done, the menu's Push item and the delete alert do not say the remote has the tag when it does not, nor that it lacks one githago just pushed | 2026-12-28, 0.1.46, one remote and one tag, MaxOps = 2, MaxReads = 3: `RemoteTagsCache.cfg` (suggested fix) passes (654 distinct states); `RemoteTagsCacheAsWritten.cfg` (the code) exits 12. 0.1.48 took the fix (a stale landing also clears `again`, as the model now does): `RemoteTagsCache.cfg` is the code and passes (728 distinct states); `RemoteTagsCacheAsWritten.cfg` keeps 0.1.47 and exits 12 (93). Left out: outside changes to the remote (followed at the next fetch by design), several remotes read in one task (they make the window longer), a failed `ls-remote` (leaves the remote unknown) |
| `TagUndo` | `Store::undo` / `redo` / `travel` (`src/store.rs`); `Step::of_tag`, `go_tag`, `TagOp::Restore` (`update-ref <ref> <oid> ""`) and `TagOp::Delete` (`update-ref -d <ref> <oid>`), `History::forget`'s tag branch (`src/undo.rs`, `src/git.rs`) | Undo / Redo of a tag delete never replaces or deletes another tag of the name (NoClobber); a tag step that can't apply drops only itself, the HEAD step under it stays (HeadStepKept) | 2026-12-28, 0.1.46, one HEAD step under one tag step, MaxOutside = 2, MaxPress = 4: `TagUndo.cfg` (the code) passes (357 distinct states); `TagUndoNoCas.cfg` exits 12 on NoClobber, `TagUndoForgetAll.cfg` exits 12 on HeadStepKept. Left out: HEAD steps split into check and move (UndoGo), the object pruned by git (a refusal like any other), KEEP's cap |
| `SidebarFolders` | `SidebarState.folders` / `query_closed` (a signal per list), `Store::set_folder` (reads `queried` untracked), `Store::follow_query` (0.1.52: an effect per query, each clearing its lists' `query_closed`) (`src/store.rs`); `tree_rows`, `folder_cell`, `tree_keys`' → / ←, `reveal` from `local_rows`' `RowFocus::Local` effect (`src/shell/sidebar.rs`) | once the turn's effects have run, a list under a query shows every folder open but those the user closed during this very query of that list; a list with no query shows each folder as the user (or a reveal) last left it, else its default (`FoldersRight`) | 2026-12-29, sidebar tree 0.1.51 (uncommitted on `2b21f3a`), lists B (LOCAL/REMOTE/TAGS, `filter`) and W (Worktrees, `worktree_filter`), folders f g, queries 0..2, MaxSteps = 6: `SidebarFoldersAsWritten.cfg` (0.1.51) exits 12 on `FoldersRight` at depth 4 (B's query 1, press closes B/f, W's query typed: B/f opens again though B's query never changed); `SidebarFolders.cfg` (fix: clear only the changed list's entries) passes (13,453 distinct states). 2026-12-29, 0.1.52: the code is the fix (`SidebarFolders.cfg`, 13,453 distinct states, exit 0); `SidebarFoldersAsWritten.cfg` keeps 0.1.51 and exits 12; `SidebarFoldersNoClear.cfg` and `SidebarFoldersSetIgnoresQuery.cfg` (mutations) exit 12. Effects run in the turn of the write (nsh; see `PromptInert`); `EffectsLate = TRUE` is kept as a knob, not run. Leaves out: the tree's shape (rule 1, chains: `ref_tree` unit tests), repository switching (state is per `Store`), the defaults' exact paths |
| `SidebarTreeDeleteFocus` | `Store::branch_op`'s `RowFocus::LocalAt(at)` (`at` from `snapshot.local`, git's refname order) (`src/store.rs`); `local_rows`' `LocalAt` effect and `ref_rows`' `TagAt` effect (skip `at` in the new list, first name in `listing.keys`, else the last key) (`src/shell/sidebar.rs`); `ref_tree::ref_rows` (folders first, rule 1) | after a Delete the keyboard lands on the row the user saw right after the deleted one if it is still listed, else the last row, else the header; never on a row not shown (`NextRow`) | 2026-12-29, sidebar tree 0.1.51, refs a b/x b/y b/z z, folder b open or closed, MaxDrops = 2: `SidebarTreeDeleteFocusAsWritten.cfg` (the code) exits 12 on `NextRow` at depth 3 (rows b/ b/x b/y b/z a z; delete `a` (at = 0): the code focuses b/x at the top, the row after `a` was z); `SidebarTreeDeleteFocus.cfg` (fix) passes (107 distinct states). The code never focuses a hidden row (checked in the same invariant). Leaves out: the filter (as `StashDropFocus`), a push or fetch mid-delete, case-insensitive vs byte order (another source of the same mismatch). 2026-12-29 round 2: the code is now `Mode = "tree"` (`RowFocus::LocalAfter` / `TagAfter { keys, name }`, `ref_tree::key_after`), on the assumption that `keys` are the rows LOCAL (TAGS) showed. `SidebarTreeDeleteFocus.cfg` passes, `SidebarTreeDeleteFocusAsWritten.cfg` (round 1) exits 12. The assumption fails for LOCAL: see `SidebarShownKeys` |
| `SidebarShownKeys` | `Store::note_shown_keys(tags, keys)` into `Focusing.shown_local` / `shown_tags` (`src/store.rs`), called from an effect in `local_rows` (`false`) and in `ref_rows` (`tags`: `false` for REMOTE, `true` for TAGS) (`src/shell/sidebar.rs`); `Store::branch_op` copying `shown_local` into `RowFocus::LocalAfter`; `ref_tree::key_after`; `ever_open(remote_open)` (REMOTE has no keys until first opened) | after a Delete of a LOCAL row the keyboard lands on the row shown right after it if still listed, else the last row, else the header (`NextRow`) | 2026-12-29, sidebar tree 0.1.51 round 2, LOCAL m1 m2 m3, REMOTE origin/ origin/r1 origin/r2, MaxDrops = 2; each note effect reruns when its own keys memo changes (first read, opening REMOTE, typing or clearing the filter, a landing), in either order: `SidebarShownKeysAsWritten.cfg` (the code) exits 12 on `NextRow` at depth 6 (first read: LOCAL writes m1 m2 m3; the user opens REMOTE: REMOTE writes origin/ origin/r1 origin/r2 over it; delete m1: `keys` = REMOTE's rows, `key_after` finds no m1 and no LOCAL key in them, falls to the last: m3, not m2); `SidebarShownKeys.cfg` (REMOTE does not write `shown_local`) passes (283 distinct states). 2026-12-29 round 3: the code now matches `Mode = "fix"` (`ref_rows` calls `note_shown_keys(true, ..)` only when `tags`; REMOTE has no note effect): `SidebarShownKeys.cfg` exit 0, `SidebarShownKeysAsWritten.cfg` (round 2) exit 12. Leaves out: the tree shape (`SidebarTreeDeleteFocus`), TAGS (only TAGS writes `shown_tags`), a fetch changing REMOTE's keys (another way to the same write) |
| `BranchLeadPin` | `Weaving.pin`, the `lead` memo, `Store::select_branch`, `settle_pin` (called after `snapshot.set` in `refresh_focusing_held`'s apply), `branch_op`'s rename `done`, `run_then` / `start`, `Loads::finish` (`src/store.rs`); `local_rows`' press (HEAD's row pins `None`) (`src/shell/sidebar.rs`); docs/design/branch-lead-lane.md 3.2 | once no operation runs and no read is in flight, lane 0 holds the branch the user last chose in the sidebar (following its name through a rename), or HEAD's when they chose none, it is gone, or they checked out since | 2026-12-30, 0.1.55 (uncommitted on `eb348bd`), branches main / topic / topic2, MaxClock = 5 (read and operation starts): `BranchLeadPin.cfg` (a fix) passes (139,948 distinct states; also at MaxClock = 7), `BranchLeadPinHeadTopic.cfg` (the fix, HEAD on topic) passes (105,209); `BranchLeadPinAsWritten.cfg` (the code) exits 12, and so do `...AsWrittenRename.cfg` (a read started before the rename lands after its `done`, or one started during it lands before: `gone` clears the pin), `...AsWrittenHeadRename.cfg` (pin main, rename the checked-out topic: `Snapshot::head` changes name, `moved` clears the pin) and `...AsWrittenCheckout.cfg` (HEAD's row pressed after the checkout's `done`, before its read: the press stores `None`). A read reads refs and HEAD atomically as it starts; external checkouts, deletes, remote pins, solo and `Pin::Commit` (no press reaches it) are left out |
| `BranchLeadPinCode` | `BranchLeadPin` redone for round 2's `settle_pin` (`pin_at` gate on both rules, `gone` only outside `busy`, `moved` unless HEAD's name is `head_renamed`), `stamp_pin` in `select_branch` and the rename's `done`, `clear_pin_for_checkout` in `act` / `new_branch` / `checkout_pull_request` (`src/store.rs`); `local_rows`' press (`src/shell/sidebar.rs`) | as `BranchLeadPin` | 2026-12-30, 0.1.55 round 2 (uncommitted on `eb348bd`), main / topic / topic2, MaxClock = 5: `BranchLeadPinCode.cfg` / `...CodeMain.cfg` (the code) exit 12 at depth 6 (HEAD's row pressed after the checkout's `done`, before its read); `...CodePress.cfg` / `...CodePressBusy.cfg` (the code with the press fix) exit 12 at depth 8 (pin main, rename HEAD's topic: a read started after `git branch -m` lands before `done`, `head_renamed` is not set yet, `moved` clears the pin); `...CodeRaceFix.cfg` / `...CodeRaceFixMain.cfg` (race fix, press as written) exit 12; `...CodeRaceFixPress.cfg` (62,208 distinct), `...RaceFixPressMain.cfg` (68,724), `...RaceFixPressBusy.cfg` (116,053) pass. External checkouts are still left out: the race fix sees one only from the second read after a pin or an operation |
| `BranchLeadPinExternal` | `BranchLeadPinCode` plus a third branch `side`, checkouts in a terminal (the watcher's read starts after) and failed operations (`Store::start`'s `Err` arm: `busy` false, `operation_ended`, no `done`); round 4's `Weaving.head_seen` / `op_at` / `pin_at`, `Store::operation_ended`, `stamp_pin`, `select_branch` (forgets `head_seen` only when `started > applied`), `settle_pin` (`src/store.rs`); `local_rows`' press, HEAD's row pinned too (`src/shell/sidebar.rs`) | as `BranchLeadPin`, with design 3.2's "HEAD changes branch: HEAD leads again" for outside checkouts | 2026-12-30, 0.1.55 round 3 (uncommitted on `eb348bd`), main / topic / topic2 / side, MaxClock = 5, presses while busy: `...ExternalNoOutside.cfg` passes (1,101,200 distinct states, depth 24); `...ExternalCode.cfg` exits 12 at depth 4 (pin topic, check out main in a terminal, the watcher's read lands: it is the first read after the press, so it only records `main` and the pin stays); `...ExternalBaseFix.cfg` (a fix) exits 12 at depth 7 on a residual race. 2026-12-30, round 4: `BaseFix = TRUE` is the code, with the press's reset narrowed from "a read in flight" to "a read that may still apply" (with any read in flight, `...ExternalCode.cfg` exited 12 at depth 8: a stale read in flight at the press was dropped, the baseline stayed empty, and an outside checkout after the press only recorded). `...ExternalCode.cfg` (`ExtSettles`: no operation starts while an outside checkout's read is in flight) passes (1,752,763 distinct states, depth 24); `...ExternalNoOutside.cfg` passes (1,282,769, depth 24); `...ExternalBaseFix.cfg` (the residue in) exits 12 at depth 7; `...ExternalRound3.cfg` exits 12 at depth 4. Outside checkouts only when no read is in flight (`ExtQuiet`); detached HEAD mid-rebase, remote and commit pins left out |
| `BandEase` | `row_band`'s `seen`, `at` and `duration` closure (`src/shell/history.rs`), `Weaving.laid` bumped in the `rows` memo and `Store::layouts` (`src/store.rs`), nsh-core 0.11 `StyleRefinement::resolved` (one computation over every bound part); docs/design/branch-lead-lane.md 10 | a band colour a re-layout changed does not ease; one only the selection changed eases (FAST) as before | 2026-12-30, 0.1.55 (uncommitted on `eb348bd`), MaxLaid = 4: `BandEase.cfg` (a fix) passes (119 distinct states); `BandEaseAsWritten.cfg` (the code) exits 12 on `EaseRule` in 3 states: the `rows` memo reruns without changing this row's `at` (a page, a refresh, a WIP change), so its style does not run and `seen` stays behind; the next selection of that row runs the style, `seen != laid`, duration 0: the selection band snaps. Assumes nsh resolves all bound parts of a style together (read in `resolved`); reduced motion and the transition's own timing are left out |

| `HistoryVimSeq` | `keys::bind_chord` (`then == first` branch: `take` / `arm`, `PENDING`, `PRESSES`, `set_timeout(SEQUENCE_WAIT)`; the single branch clearing `PENDING`), used by `bind_while` and `menu_bar` (`src/shell/keys.rs`, `src/shell/menu_bar.rs`); `HistoryFirst`'s `g g` (`src/keymap.rs`, `src/shell/history.rs`) | `g g` runs First Commit exactly when the second g follows a first g within the wait with no other key between (`SeqExact`, the task's); the same with only bound keys counting as between (`SeqBound`, what keys.rs documents) | 2026-12-30, rigor review of 0.1.60 history vim keys (uncommitted on `b9b5673`), MaxKeys = 6, timers run in the order set: `HistoryVimSeq.cfg` (the code, `SeqBound`) passes (202 distinct states); `HistoryVimSeqAsWritten.cfg` (the code, `SeqExact`) exits 12 in 4 states (g arms PENDING; j, which no binding takes, reaches nothing in keys.rs; g within the second takes PENDING and runs First Commit); `HistoryVimSeqCharFix.cfg` (an unbound printable key clears PENDING) passes `SeqExact` (233); `HistoryVimSeqNoCount.cfg` (mutation: the timer clears without the PRESSES check) exits 12 on `SeqBound` (g g runs, g arms press 3, press 1's timer clears it, the next g arms instead of completing). Leaves out: named keys bound with `on_key_with` directly (a file list's ↑ ↓, Escape, Tab: like j, they do not cancel), mouse clicks, keys typed in a field (NotEditing: no handler runs), a late timer under load (a g a little past 1 s may still complete), the `x y` branch with two different keys (same take / arm) |
| `HistoryVimSeqTable` | round 2 of 0.1.60: `keys::bind_chord`'s `armed` effect binding `on_key_char(options, cancel)` while a `g` waits (`src/shell/keys.rs`); nsh-platform-macos 0.11 `keymap.rs` (the main thread matches each key against the mounted table: `find_with`, then `takes_typed` / `find_typed`, a typed key with no typed binding goes on unheard), nsh-core `sync_keys` (`Prop::Keymap` mounted after the engine thread's handler and effects) | `g g` runs First Commit exactly when the second g follows a first g with no other key between (`SeqExact`) | 2026-12-30, rigor re-review round 2 (uncommitted on `b9b5673`), MaxKeys = 5, keys g and j, no timeout (HistoryVimSeq covers it). `HistoryVimSeqTable.cfg` (the code, the app's two threads) exits 12 in 4 states: g is matched and posted; j is matched before the engine has run g's handler, so the table has no typed binding and j goes unheard; the engine then arms PENDING and nothing clears it, so a following g runs First Commit. `HistoryVimSeqTableAtomic.cfg` (one key handled and its table mounted before the next, as `Headless::press_key` does) passes (33); `HistoryVimSeqTableAlways.cfg` (typed binding present whenever the chord is bound) passes (177; 749 at MaxKeys = 7). Rerun of `HistoryVimSeq*.cfg`: exits as listed; `HistoryVimSeqCharFix.cfg` is now the code's config (pass), `HistoryVimSeqAsWritten.cfg` the round 1 code. Leaves out: named keys bound with `on_key_with` outside `bind_chord` that still do not cancel (the history search's Escape, `details::step_keys`'s ← → in the file tree; ↑ ↓ now cancel), a click that re-selects the selected commit, the timer |
| `StickyFocus` | `focus_row`'s `Stuck` task (`row.measure()` then `scroll_to_index(i, 0 %, +inset)`), `step_keys`' ↑ / ↓, the not-made branch (`scroll_to_index(i, 50 %)`), `body`'s ↩ effect on `focus().details` (`row.focus()`), `provide_context(Stuck)` (`src/shell/details.rs`); nsh-platform-macos 0.11 `scroll::reveal` from `becomeFirstResponder` (animated 300 ms, from a running animation's target, blind to sticky views), `scroll::command` (a ScrollTo interrupts it); nsh-core 0.11 `ElementRef::measure` (the core's layout of the commit it goes out with) | once the keyboard's moves have settled, the focused file row is not under the stuck CHANGED FILES header (`NotUnder`) and shows whole (`Shown_`) | 2026-12-30, 0.1.57 sticky commit head (uncommitted on `830896c`). Units of 4 pt (row 7, header 10), `Above` = 14, `Made` = 1 (3 for ↩), 4 presses. `StickyFocusEnter.cfg` (the code) exits 12 at depth 2: the details scrolled 36 pt into CHANGED FILES, ↩ in the history, row 0 takes the keyboard under the header (no `Stuck` task on that path); `StickyFocusEnterFix.cfg` passes (2,968). `StickyFocusNoStuck.cfg` (mutation) exits 12 at depth 2. `StickyFocusAtomic.cfg` (the code, 400 pt viewport, 20 rows, the measure's answer and the scroll as one step) passes (50,570); `StickyFocus.cfg` (a key may come between them) exits 12 at depth 11 (↑ ×3 then ↑ onto an unmade row centres it; the older tasks then scroll their rows to the inset, the last leaves row 0 under the header); at 140 pt `StickyFocusAtomicShort.cfg` exits 12 on `Shown_` (↓ ×4 from the top before the first task runs: row 1's task scrolls row 1 back to the inset, row 4 is cut at the bottom). Guard only (`Fix`): `StickyFocusGuardShort.cfg` and `...GuardAtomicShort.cfg` exit 12 on `NotUnder` (↓ starts a 28 pt reveal, ↑ ×3 within its 300 ms: the tasks measure the offset before the animation, row 0 ends under the header). Guard + `focus_in_place` with the task revealing both ways passes: `...InPlace.cfg` (18,091), `...InPlaceFree.cfg` (68,980), `...InPlaceAtomic.cfg` (23,873), `...InPlaceTall.cfg` (1,934,194). The ↑ test in `tests/commit_head.rs` fails on the `NoStuck` mutation (scratch copy: `label:f039.txt shows whole` panics, clipped) and passes on the code. Leaves out: the wheel (the user's own scroll), Tab / Shift+Tab into a row (the platform's reveal, no task), the tree's ← / → (same `focus_row`), zoom, a refresh changing the list mid-task, the CHECKS header (no keyboard rows) |
## Open findings

- **0.1.60 round 2, open (minor): an unbound key typed right after `g` can
  still be missed** (`HistoryVimSeqTable.cfg`, exit 12 on `SeqExact`). The
  round 2 `on_key_char` cancel binding exists only while `armed`, and it is
  made on the engine thread after g's handler runs; the main thread matches
  keys against the table it has mounted. A j typed before that table
  arrives finds no typed binding and is never heard: `g j g` typed quickly
  (or under load) still runs First Commit. The headless test presses one
  key at a time, so it cannot see this (`HistoryVimSeqTableAtomic.cfg`
  passes). Fix: bind the `on_key_char` cancel for as long as the sequence
  chord is bound, not only while armed (`HistoryVimSeqTableAlways.cfg`
  passes); githago has no other typeahead (`on_key_char` / nsh-base
  `Listbox`) for it to take keys from. Still not cancelling: Escape in the
  history search, ← → in a file tree (`details.rs` 308/317), a click that
  re-selects the selected commit.
- (Resolved in 0.1.60 round 2 for keys handled one at a time: a key no
  binding takes did not cancel a waiting `g`, `HistoryVimSeqAsWritten.cfg`
  exit 12 on the round 1 code. Round 2 binds `on_key_char` while armed,
  cancels in non-sequence chords, `step_keys` ↑ ↓ and on a selection
  change; `HistoryVimSeqCharFix.cfg` passes.)

- (Resolved in 0.1.57 round 3, both looks: `body`'s ↩ effect now calls
  `Stuck.clear(path)`, which the shown list sets in `focus_row` with its
  path-to-key mapping (Path: the path; Tree: `f:<path>`), and runs the
  same `clear_of_stuck` check as `StickyFocusEnterFix.cfg`. Round 3 rerun:
  all `StickyFocus*.cfg` exit as listed in the table. Mutation in a
  scratch copy (tree_list's mapping back to the identity) fails
  `tree_enter_never_puts_the_first_row_under_the_stuck_header` with row
  y = 224 under the header y = 220, h = 40; the code passes 4 of 4 in
  `tests/commit_head.rs`. The entry below is kept for the record.)
- **0.1.57, was open: ↩ in the history puts the first file row under the stuck
  CHANGED FILES header** (`StickyFocusEnter.cfg`, exit 12 at depth 2 on
  `NotUnder`). Scroll the details a little into CHANGED FILES (row 0 still
  made), keyboard in the history, ↩: `body`'s effect on
  `focus().details` calls `row.focus()` on the first row, not
  `focus_row(0)`, so no `Stuck` task runs; the platform's reveal either
  does nothing (row 0 inside the viewport, under the header) or puts its
  top at the viewport's top, all of it under the 40 pt header. The
  keyboard is on a row the user cannot see until the next ↓. Fix: route
  that focus through the list's `focus_row(0)` or run the same check
  (`StickyFocusEnterFix.cfg` passes).
- **0.1.57, open minor: a `focus_row` task acts for a row that no longer
  has the keyboard** (`StickyFocus.cfg`, `StickyFocusAtomicShort.cfg`, exit
  12). The task never checks that row `i` still has the keyboard, so a
  burst of ↑ / ↓ (key repeat on a busy main thread, a short pane) lets an
  older task scroll its row back to the inset after the keyboard moved on:
  the focused row ends under the header or cut at the bottom. Also, with
  the guard, the task measures the core's offset while the platform's
  300 ms focus reveal still animates (`StickyFocusGuardShort.cfg`), so a
  quick ↓ then ↑ ↑ ↑ in a short pane ends under the header. Fix: act only
  when `at_key(keys, cursor) == Some(i)`, and focus with
  `focus_in_place` so the task does the whole reveal (under the header:
  `scroll_to_index(i, 0 %, inset)`; past the bottom:
  `scroll_to_index(i, 100 %, 0)`), `StickyFocusInPlace*.cfg` pass.
- **0.1.55 round 4, open minor: an operation started while the watcher's
  read of an outside checkout is in flight keeps the pin**
  (`BranchLeadPinExternalBaseFix.cfg`, exit 12 at depth 7 on
  `LeadsChosen`; accepted). Pin topic, `git checkout main` in a terminal,
  and before the watcher's read lands start an in-app operation (a rename;
  it may fail): that read lands during the operation (not judged: `busy`)
  or after its end (not judged: started before `op_at`), and the
  operation's own read only records `main`. The pin stays until the user
  presses another row or checks out in the app. The window is the
  watcher's debounce plus one read.
- (Resolved in 0.1.55 round 4: `Weaving.head_seen` is kept apart from the
  pin; every read landing outside `busy` after the last operation's end
  records it, only `Store::operation_ended` forgets it, and a press forgets
  it only while a read that may still apply is in flight;
  `BranchLeadPinExternalCode.cfg` exit 0, `...ExternalRound3.cfg` exit 12;
  `tests/branch_lead.rs` `a_checkout_in_a_terminal_gives_lane_0_back_to_head`
  passes, and fails with the press forgetting the baseline)
  **0.1.55 round 3: a checkout in a terminal right after a press keeps the
  pin** (major, new in round 3; `BranchLeadPinExternalCode.cfg`, exit 12 on
  `LeadsChosen`). `select_branch` -> `stamp_pin` forgets `pin_head`, and a
  press starts no read, so the first read after the press is usually the
  watcher's read of the terminal's `git checkout`: `settle_pin` only records
  the new HEAD name and never compares, and the old pin keeps lane 0 against
  design 3.2. Round 2 caught this plain case. Fix: keep the HEAD-name
  baseline apart from the pin; every read landing outside `busy` after the
  last operation's end records it; reset it only at an operation's end; a
  press keeps it unless a read is in flight (`...ExternalBaseFix.cfg`; still
  exits 12 on a narrower race: an operation ends while the watcher's read of
  an outside checkout is in flight).
- (Round 3: fixed; `BranchLeadPinCodeRaceFixPress*.cfg` pass, and
  `BranchLeadPinCodeRaceFix.cfg`, the code with HEAD's row pinning None,
  fails only on the minor press finding below)
- **0.1.55 round 2: a read landing during a rename of HEAD's branch drops
  the pin** (major; `BranchLeadPinCodePress.cfg`, exit 12 on
  `LeadsChosen`). Round 2 fixed the rest of the finding below (the
  `pin_at` gate; `gone` only outside `busy`; the deterministic HEAD
  rename via `head_renamed`). Left: pin `main`, rename the checked-out
  `topic` to `topic2`; a read (Cmd-R, a page) that reads the disk after
  `git branch -m` lands before `branch_op`'s `done`. `head_renamed` is set
  only in `done`, so `moved` is true and the pin goes. Second trace (same
  rule, `BranchLeadPinCodeRaceFix*.cfg` before the press fix): after a
  checkout's `done`, the user pins a branch; a read started after the
  press lands before the checkout's own read; `moved` compares against the
  pre-checkout snapshot and drops the pin. Fix (`...CodeRaceFixPress*.cfg`
  pass): compare HEAD's name not with the previous snapshot but with the
  name the first read started after the pin / the last operation's `done`
  saw (outside `busy`); stamp `pin_at` at every operation's `done`.
- (Round 2: partly fixed, see above)
  **0.1.55: a pin is dropped by a read that does not mean it** (major;
  `BranchLeadPinAsWrittenRename.cfg` and `BranchLeadPinAsWrittenHeadRename.cfg`,
  exit 12 on `LeadsChosen`). `settle_pin` runs on every applied read and
  clears the pin when its branch is missing or `Snapshot::head`'s name
  differs from the last snapshot's. (1) Rename the pinned `topic` to
  `topic2` while a read is in flight (a page, Cmd-R, a fetch's read): that
  read, started before the rename, lands after `branch_op`'s `done` moved
  the pin to `topic2` and lacks `topic2`; or one started during the rename
  lands before `done` and lacks `topic`. Either way the pin goes and HEAD
  leads, against 3.2's "renaming the pinned branch moves the pin" and
  "a pin is only cleared by a successful read that lacks its branch".
  (2) Pin `main`, rename the checked-out branch: HEAD did not change
  branch, but its name did, so `moved` clears the pin (deterministic, no
  race). Fix (`BranchLeadPin.cfg` passes): let go of a gone pin only
  outside an operation and only on a read started after the pin was set
  or moved (`Loads.started` kept with the pin); clear the pin as the
  user's checkout starts, and on a read only for a HEAD change that no
  in-app operation explains (not a rename of HEAD's branch).
- (Resolved in 0.1.55 round 4: `local_rows` pins HEAD's own row too;
  `BranchLeadPinCodeRaceFixPress*.cfg` describe the code and pass)
  **0.1.55: HEAD's row pressed between a checkout's end and its read
  stores no pin** (minor; `BranchLeadPinAsWrittenCheckout.cfg`, exit 12).
  `local_rows` pins `None` for `r.is_head` of the snapshot still showing
  the old HEAD; the checkout's read then moves HEAD and the old branch the
  user chose is not on lane 0. Fix: pin the pressed branch even when it is
  HEAD's (the lead id is the same, so nothing re-runs).
- (Resolved in round 2: `row_band` keeps `(layouts, at)`; `BandEase.cfg`
  exit 0 now describes the code, `BandEaseAsWritten.cfg` exit 12)
  **0.1.55: the first selection after a re-layout does not ease**
  (major, a regression of the selection band's FAST ease;
  `BandEaseAsWritten.cfg`, exit 12 on `EaseRule`). `Weaving.laid` grows
  every time the `rows` memo runs (pages, refreshes that change the
  history or the WIP rows, lead changes), but a row's band style only
  runs when one of its bound parts changes. A row whose `at` stayed the
  same keeps an old `seen`; the next press on it (and the row it leaves)
  runs the style, `seen != laid`, and the duration is 0. Fix
  (`BandEase.cfg` passes): return 0 only when `at` itself changed in this
  run and `laid` moved (keep the last `at` beside `seen`), else FAST.


- (Resolved in round 3: `ref_rows` runs the note effect only for TAGS;
  `SidebarShownKeys.cfg` exit 0, `SidebarShownKeysAsWritten.cfg` exit 12;
  `tests/row_focus_remote.rs` passes, and fails with focus on m3 with the
  fix reverted)
  **0.1.51 round 2: after REMOTE has been opened (or the filter typed
  with REMOTE open), a Delete in LOCAL sends the keyboard to LOCAL's last
  row** (major; `SidebarShownKeysAsWritten.cfg`, exit 12 on `NextRow`).
  `ref_rows` is used for REMOTE with `tags = false`, so its effect
  `store.note_shown_keys(tags, listing.keys.get())` writes REMOTE's rows
  into `shown_local`, the slot `branch_op` copies into
  `RowFocus::LocalAfter`. With REMOTE's rows there, `key_after` finds
  neither the deleted name nor any LOCAL key and takes the last LOCAL
  row. Fix: give REMOTE no slot (`note_shown_keys` only for LOCAL and
  TAGS: e.g. pass an `Option<bool>` or a `RefTree`, `None` for REMOTE).
  Test: open REMOTE, Tab to a LOCAL row that is not second to last,
  ⌘⌫; `row_focus` passes only because the repo has no remotes.
  Confirmed headless in a scratch copy (`zz_delete_focus`: main m1 m2
  m3, origin/r1 origin/r2; Remote (2) pressed, m1 deleted: the focus is
  on m3; with REMOTE never opened, on m2; with the note effect made only
  for TAGS, on m2 in both).
- (Resolved in round 2, see `SidebarShownKeys` for what remains)
  **0.1.51: after a Delete in a ref tree the keyboard can jump far from
  the deleted row** (major; `SidebarTreeDeleteFocusAsWritten.cfg`, exit 12
  on `NextRow`). `RowFocus::LocalAt(at)` / `TagAt(at)` is a place in git's
  refname order, and the effects walk that order from `at` for the first
  shown name. The tree shows folders first and loose refs after (and
  sorts without case), so the next name in git's order is often not the
  next row: delete the loose branch `a` below folder `b` (rows b/ b/x b/y
  b/z a z) and the keyboard goes to b/x at the top, not z. Fix: key the
  focus by the rows shown at the delete (the next key after the deleted
  one in `listing.keys` that is still listed), as `StashDropFocus.cfg`
  suggests by id.

- **0.1.43: File stays on its skeleton with no row selected** (minor; a
  code path, not modelled). `follow_text` returns without a read when
  `selected()` is None and `at` is None or the work tree. `read_file_log`
  leaves `at` None when the first read of FILE HISTORY fails
  (`Load::Failed`, `first_of` gives None unless the file is changed), so
  File shows "Loading file" for good while the column shows the error and
  Try again (Blame reads HEAD in the same case). Fix: show the column's
  failure (or a notice) in File when the list failed, or read the text at
  HEAD as Blame does.

- **follow_diff: an older refresh read of the same diff can land last**
  (minor; from before 0.1.43, shown with Full: `DiffFullSettles.cfg`, exit
  12 on `Settles`). `still_asked` compares the source and the git
  arguments only. Two snapshot changes start two reads with the same ones;
  if the first finishes last it is applied, and the work tree's diff (or
  Full) shows the file as it was until the next read. Fix: a read number
  bumped by the effect, checked on landing, as `read_text` does.

- **0.1.41: a far step lands over the user's own selection** (major;
  `SearchSeekAsWrittenYank.cfg`, exit 12 on `NoYank`). `go_to` to a match
  whose row is not loaded keeps `Run.target` until `load_upto`'s read is
  applied; nothing the user does in the history (a press, the arrow keys)
  lets it go, so `match_landed` -> `land_seek` selects and scrolls to the
  match after the user chose another row. Fix: `select` / `select_row` /
  `step_selection` (any selection not by `land_seek`) clear the target and
  `Search.loading` (`SearchSeek.cfg` passes).

- **0.1.41: a rerun unlights the matches past the first 200** (major;
  `SearchSeekAsWrittenShrink.cfg`, exit 12 on `LitNoShrink`). Every
  applied read with the band open (a watcher read, each `load_more` page
  while scrolling, the far step's own `load_upto`) calls `rerun_search`,
  whose `land` replaces the whole `Lit` with `Hits::first(FIRST_IDS)`: on
  crepe (343 matches) matches 201..343 lose their fill, the selected one
  its `find-current`, and the count drops to `200+ matches`, until
  `land_all`, which a further read's rerun stops again. `HistorySearch`
  passes because its `Finish` lights the whole list in one step. Fix:
  a rerun of the lit query keeps the complete `Lit` until its own
  `land_all` (or merges), e.g. `land` skips replacing a complete `Lit` of
  the same text when the new one is partial (`SearchSeek.cfg` passes).

- **0.1.41: `Loading…` stays with nothing loading** (minor;
  `SearchSeekAsWrittenFail.cfg` and `SearchSeekAsWrittenDrop.cfg`, exit
  12 on `LoadingEnds`). `Search.loading` is cleared only by `go_to`,
  `land_seek`, `match_landed`'s let-go, a clear and Close. A failed or
  dropped `load_upto` read calls no `match_landed`, and
  `drop_stale_target` (a new query landing) lets the step go without
  clearing it; the count then reads `Loading…` instead of `n / N` or
  `No matches`. Fix: clear `Search.loading` wherever the target is let go,
  and run `match_landed`'s let-go on a failed or dropped apply.

- **0.1.39 round 2: a stash pushed elsewhere during a Drop shifts the
  focus** (minor; `StashDropFocusSkipPush.cfg`, exit 12 on `NextShown`).
  `stash_op_focusing` keeps the dropped stash's place `at`, not its id or
  the ids shown. A `git stash push` from another tab or a terminal between
  the read of `at` and the refresh adds one stash on top, so `skip(at)`
  starts one stash early and the keyboard can land on the dropped one's
  predecessor rather than the next one shown. The same was true in 0.1.38
  (no filter), so this is not new. Fix: carry the ids shown after the
  dropped one in `RowFocus::Stash` and take the first still listed
  (`StashDropFocus.cfg`, by id, passes).

- **0.1.30: the mouse's Back closes Settings with Settings' own dialog up**
  (major; `MouseBackPressAsWritten.cfg`, exit 12 on `DialogStays`).
  `MouseBack::press` closes Settings (`prefs.close()`) before anything
  checks `store.prompt`; the pane's Back has the check, but Settings is
  handled first. Settings ▸ Repositories ▸ Add remote… (and a remote's
  Remove) put their dialog in the shown repository's `store.prompt`, so a
  Back over that dialog closes Settings and the same dialog reappears over
  the repository pane (`prompt_layer(store, .., !prefs.shown)`). The same
  press ends a shortcut being recorded, which Escape leaves to the
  recorder. Fix: in `press`, after the palette and Clone checks, return
  when `ws.current()`'s store has a prompt or `prefs.recording` is set
  (`MouseBackPress.cfg`). Confirmed headless in a scratch copy (a probe in
  the style of `tests/aux_click.rs`: Settings ▸ Repositories ▸ Add remote…,
  `press_button(.., MouseButton::Back)` over the dialog: before
  `settings=true dialog=true`, after `settings=false dialog=true`).
- **0.1.30: a strip wheel between a page landing and its size report stops
  at the old bottom** (minor; `StripBottomShort.cfg`, exit 12 on `NoShort`).
  Dropping the `rows` guard fixed A8f (`StripBottomBefore.cfg` shows the
  0.1.29 side) but `top` now trusts `content` in the frame after
  `load_more` grows the rows and before `on_content_size_change` reports:
  a strip wheel there is clamped to where the list already is. Fix (if
  wanted): keep `rows`, set it in `on_content_size_change` too, and pull
  `offset` back to the reported bottom there (`StripBottomRowsClamp.cfg`).
- **Latent: `MouseBack` tokens restart at 1 when the slot empties**
  (minor, not reachable today; `MouseBackSlotOverlap.cfg`, exit 12). Safe
  while one `dynamic` makes one pane at a time; a pane that outlives the
  next one made (an exit motion on the pane) could clear its successor's
  Back. Fix: a counter in `MouseBack` that only grows
  (`MouseBackSlotCounter.cfg`).

- **Fixed in round 3** (`KeyBindList.cfg`, `KeyBindCount.cfg` pass):
  `Focusing.lists` counts the file lists with the keyboard
  (`details::hold_keyboard`, in both `file_list` and `tree_list`) and the
  history's `live` requires it to be 0. Was: **0.1.22: a hand edit of keymap.json takes ↓/↑ from a focused file
  list** (blocker; `KeyBindListAsWritten.cfg`, exit 12). Round 2 fixed the
  File History case (`KeyBindOrder.cfg` passes) and the reverting read
  (`KeymapReload.cfg` passes). But `bind_while` still remakes the history's
  keys newest on every keymap change, and while a row of the details', the
  changes' or a stash's file list has the keyboard the history is
  `live` and `browsing()`: after a reload ↓ moves the history to the next
  commit instead of the next file. Fix: H not live while a file list has
  the keyboard (a tracked focus signal in `live`), or remake a command's
  bindings only when its own keys change and have the lists remake theirs
  after (`KeyBindList.cfg`).
- **0.1.22: a save writes over an unread hand edit** (minor;
  `KeymapReloadHand.cfg`, exit 12). Last writer wins: a key recorded in the
  2 s after an editor saved keymap.json replaces the edit; with the file
  then broken, the fixed text is moved to `.bak` with a note that it had an
  error. Fix (if wanted): before saving, read the file and, when it differs
  from `keymap_seen`, apply it first or keep it as `.bak`.

- **0.1.20: a launch whose saved tab is gone draws the first tab in Blue**
  (major; `RepoAccentAsWritten.cfg`, exit 12). `initial_tabs` drops a
  removed folder with `retain` but keeps `active`, so [alpha, beta, gamma]
  shown at gamma with gamma removed launches with `active = Some(2)` past
  the list. `App()` reads `tabs.repos.get(2)` = None and installs Blue;
  `Workspace::new` shows the first tab, alpha; `window()` starts
  `installed` at alpha's colour, so `install` sees no change. Alpha's pane
  has Blue's accent and wash while its marks are violet, until another tab
  is shown or a different hue is picked for alpha (picking alpha's own
  colour again is still a no-op). Confirmed headless (see the table). Fix:
  give `App()` the same fallback as `Workspace::new` (`.or(first)`,
  `RepoAccent.cfg`), or start `installed` from what was installed / install
  once at mount (`RepoAccentMount.cfg`); both pass.
- **0.1.20: the sidebar edge leans on nsh finding a gone pane's handle**
  (minor, hardening; `SidebarEdgeNoReach.cfg`, exit 12). `Geometry.live` is
  the window's and outlives the pane whose `Edge` began the drag. Today the
  release of a drag held across ⌘N or ⌘W still runs `end` (the handle's
  host is `window()`), so `SidebarEdge.cfg` passes; the gone Edge's `from`
  reads 0.0, so even a press that never moved saves the shown width then
  (harmless except in a narrow window, where the clamped width replaces a
  wider saved one). If nsh stopped delivering to removed nodes, as it does
  for the history's strips, `live` would stay set: the sidebar would ignore
  key steps and a relaunch would show the old saved width. Hardening: end
  the drag in a `cleanup` of `repository()` (as `ColumnEdges::strips_gone`;
  `SidebarEdgeCleanup.cfg`, passes).

- **0.1.19 round 3: a key step in the frame of a strip's ScrollTo is lost
  to the next strip wheel** (minor; `StripWheelHoldFrameAsWritten.cfg`,
  exit 12). The frame reports only the offset after both moves, never the
  strip's target, so `landed` stays false and the hold keeps the old target
  until `WHEEL_HOLD` runs out. Fix: end the hold (`holding = false`,
  `wheels += 1`) in the `reveal` effect before `list.scroll_to_index`
  (`StripWheelHoldFrame.cfg`, passes).
- **Fixed in round 3**: the strip wheel's hold dropping every other move of
  the list (below). `StripWheelHold.cfg` (`land`) now describes the code and
  passes.
- **0.1.19 round 2: the strip wheel's hold drops every other move of the
  list** (major; `StripWheelHoldAsWritten.cfg`, exit 12). While `holding`
  (250 ms after a strip wheel) `commit_list`'s `on_scroll` keeps `offset`
  for any report, not only the strip's own: a notch beside the strip after
  nsh's 200 ms latch, a new trackpad gesture beside, or a key step's
  `scroll_to_index` moves the list and is not recorded. The next strip wheel
  aims from the stale target and the list jumps back; the timer only clears
  `holding`, so `offset` stays stale until the list reports again. Fix: end
  the hold on the report of the last target (`|e.offset - s.offset| < 0.5`),
  record the latest report even while holding and let the timer go onto it
  (`StripWheelHold.cfg`); the timer-only resync is not enough
  (`StripWheelHoldResyncOnly.cfg`, exit 12).
- **Fixed in round 2** (the three findings below): `StripWheel.cfg` and
  `ColumnEdgeHot.cfg` describe the code now and pass.
- **0.1.19 body column edges: a wheel over a strip after the list remounts
  jumps to the old offset** (blocker for the change; `StripWheelAsWritten.cfg`,
  exit 12). `scrolled` lives in `history()`; `commit_list` is made anew when
  `shows` leaves Commits (a search with no match, then cleared), starts at
  the top and reports nothing until it moves, so the strip's wheel aims from
  the old list's offset. Headless: a 10 pt wheel over `col-body-edge-graph`
  moved the remounted list 250 pt. Fix: reset `scrolled` when `commit_list`
  mounts (or keep it in `commit_list`), and aim from the last target sent
  (`StripWheel.cfg`).
- **0.1.19: strip wheels in flight lose steps** (major, model only;
  `StripWheelAsWrittenInFlight.cfg`, exit 12). Two wheel events that reach
  the engine before the list's report of the first both aim from the same
  `scrolled.offset`; the second overwrites the first's step. A trackpad sends
  events faster than the ScrollTo / frame / report round trip. Fix as above
  (aim from the last target, hold reports while strip wheels are in flight).
- **0.1.19: the body strips go on a failed background read, and a drag
  held on one is never saved** (blocker for the change;
  `ColumnEdgeHotAsWrittenSave.cfg` exit 12, `ColumnEdgeHotAsWritten.cfg`
  exit 12). The overlay is gated on `load_error.is_none()`, but a failed
  watcher/Refresh read sets `load_error` with `loaded` still true, so the
  commits stay on screen without strips until the next good read. A strip
  removed mid-drag hears no release (nsh: no element for a removed node),
  so `dragging` stays set (the header grip stays lit) and `save()` never
  runs; a strip removed under the pointer leaves `hovered` set. Fix: gate the
  overlay on `shows == Commits` only, and give `column_edges` an
  `on_cleanup` that clears a strip's hover and drops (saves) a strip's drag
  (`ColumnEdgeHot.cfg`).

- **0.1.18 rail first show: `RailSlide` is stale on the pane** (the model
  needs updating). The review round made the pane follow `active` by one
  frame for every tab (no lag of a slide, the old pane is not kept after a
  close), made the slide end when the fill is within a point of its target,
  and made a close in place begin no slide. The model still defers the pane
  to the slide's end and has the `0 -> 0` aim. Its read half still holds.
- **0.1.18: the slide's safety timeout is owner-scoped** (minor;
  `RailSlideRemount.cfg`, exit 13). `slide::begin`'s `set_timeout` lives
  while the current owner lives. `close` from the closed tab's own button,
  and `show` from the palette, arm it under an owner about to go. Nothing
  seen loses the fill's own end, so no read was stuck. A fill made again
  would leave the read held and the pane deferred for good. Fix: arm it
  under the workspace's owner (`RailSlideRemountRoot.cfg`, passes).

- **0.1.17 round 2: a watcher read cuts scrolled results back to 200
  rows** (blocker against `HistoryKeyStep`'s `ResultsNotCut`;
  `HistoryKeyStepRerunCut.cfg` is now the code for these lengths, exit 12).
  The fix round made `search_first` read `rows.min(FIRST_ROWS)` whenever
  `rows <= HISTORY_PAGE`. `rerun_search` asks for `shown.max(HISTORY_PAGE)`,
  so a query whose shown results are 201..2000 rows (first page 200, then a
  page from the id list) is re-read as 200 rows on any refresh or watcher
  read, and `land` replaces the shown rows with them. Scratch test on crepe:
  `cache` (339 hits) with 300 shown re-reads 200 rows, `more = true`. Fix:
  let the callers say the size: `run_search` asks `FIRST_ROWS`,
  `rerun_search` asks `shown.max(FIRST_ROWS)`, and `search_first` reads
  `rows` as given.
  Fixed in round 3 as suggested: `search_first` reads `rows` as given
  (plain queries still `rows.max(HISTORY_PAGE)`), `run_search` asks
  `FIRST_ROWS`, `rerun_search` asks `shown.max(FIRST_ROWS)`.
  `HistoryKeyStep.cfg` is the code again (exit 0) and
  `HistoryKeyStepRerunCut.cfg` the code before (exit 12).
- **0.1.17: `fail_ids` leaves an exact-looking count** (minor, code path).
  After a walk fails behind a partial first page, `fail_ids` sets
  `more = false` and leaves `count` at `None`, so the band reads
  `commits_text(rows, false)`, e.g. `2000 commits`, as if the list were
  whole, under the error line. Fix: keep `+` (or show no count) when the
  list failed.

Fixed in 0.1.17 (search without scopes): the two sha-search findings below.
Every walk now runs `rev-list --stdin` over `Tips::of_scope`, the index's own
tips, so the walks and the index cannot disagree (`SearchMerge`), and a failed
id list goes to `fail_ids` (`SearchIdsDropFail.cfg` is the old landing).


- **Sha search, default scope: a partial first page and the whole list
  disagree on order** (major; round 2 of the rigor review, not a model: a
  scratch unit test on real git). `sha_first` merges the first n message hits
  of `rev-list --topo-order --max-count=n --branches --remotes --tags HEAD`
  with the index (`rev-list --topo-order --stdin` over `Tips::of_scope`),
  assuming the two walks list the same commits in the same order. They do
  not: `--remotes` also starts from `refs/remotes/origin/HEAD`, which
  `parse_refs` drops from `snapshot.remote`, so `origin/main`'s commit enters
  the live walk before `origin/aaa` and the index walk after it; with equal
  committer dates the topo orders differ. Clone with `origin/aaa` and
  `origin/main` (two "decaf" commits each, one committer second), no local
  branch, HEAD detached at the base, query `decaf`, n = 2: the first page is
  m2, m1 (`more`, no ids), `sha_ids` lands [a2, a1, m2, m1] (count 4), the
  next page from offset 2 is m2, m1 again: rows m2, m1, m2, m1, a2 and a1
  never shown. Fix: run the message walk over the same tips as the index
  (`rev-list --topo-order --stdin` with `Tips::of_scope` and the grep
  arguments), so the walks cannot disagree; this also removes the live-refs
  vs snapshot gap.
- **Sha search: a failed `sha_ids` leaves the list waiting** (minor). The
  first page landed with `more` and no ids; if `sha_ids` fails (git's error)
  its result is dropped (`if let Ok(Ok(ids))`), so `count` is never set,
  `want_page` stays set and the list's end never loads, with no error shown.
  Fix: on `Err` (not `Stopped.`) for the newest shown generation, set
  `error` or clear `more`.

Fixed in round 2 (the code now matches `ShaIndex.cfg`: `Tips::key` hashes
`head_id` read by `rev-parse --verify --quiet HEAD`, `read_index` walks the
stored tips): the index of another HEAD (`ShaIndexAsWrittenShown.cfg`) and the
build kept across a commit and its reset (`ShaIndexAsWrittenAba.cfg`). The
`AsWritten*` configs are now mutations reverting those fixes; the model's
comments still name `ref_tips`, now `Tips::key`.

- **DiffZoomEnd: ⌘+ at the end of a diff drops the last line under the
  dock** (major against the 0.1.11 brief's section 9; pre-existing scroll
  behaviour; `DiffZoomEndAsWritten.cfg`, exit 12 on `ZoomKeepsEnd`).
  `diff_pane`'s zoom effect sets `y * zoom / old`; at the end the new end is
  `(rows + inset) * zoom - viewport`, so the scaled offset falls short by
  `(zoom / old - 1) * viewport`, about 80 pt for one 10 % step in an 800 pt
  diff, more than the 8 pt of air. ⌘- is clamped to the end and is fine.
  Fix: when the offset was at the end before the step, set the new end
  (e.g. ask for a large offset, which `set_scroll_offset` clamps)
  (`DiffZoomEnd.cfg` passes).
  Re-review round 2: not fixed for ⌘+ (`DiffZoomProbe.cfg`, exit 12 on
  `ZoomKeepsEnd`). The fix's end probe (`set_scroll_offset(at + 1)` read
  back) is clamped by `scroll_range_end` as it is when the effect runs; the
  DiffView's `content_inset` prop is a binding (render effect) that nsh runs
  before user effects, so it is already at the new zoom, and nsh's
  `follow_props` may have re-measured the rows too. On ⌘+ the end has grown,
  `at + 1` is not clamped, `at_end` is false and the scaled offset is used,
  as before. The probe is right only if it ran before both
  (`DiffZoomProbeAssumed.cfg` passes). Fix: decide `at_end` from what was
  reported at the old zoom, e.g. keep `offset + viewport >= content - 1`
  from the last `on_scroll` (`DiffViewEvent::Scroll(offset, content,
  viewport)`) in a `stored` and read it in the zoom effect
  (`DiffZoomProbeReport.cfg` passes); no probe.
  Fixed in fix round 3: `diff_pane` now keeps `at_end` from `on_scroll`
  and the probe is gone (the code is `DiffZoomProbeReport`'s shape).
  Re-review round 3: fixed. nsh-core's `complete_updates` runs the
  round's render effects (the `content_inset` and `font_size` bindings)
  and then its user effects (githago's zoom effect); the bindings' writes
  queue `report_scroll` and `follow_props` for the next round, so the zoom
  effect reads `at_end` and the offset as of the old zoom
  (`DiffZoomReport.cfg` passes; `DiffZoomReportAnyOrder.cfg` exits 12).

- **DiffInset: the inset stays under Settings** (minor, not visible;
  `DiffInsetSettings.cfg`, exit 12 on `NoRoomWithoutDock`). Brief 2.3 says
  `diff_clearance` answers 0 while `prefs.shown` (the dock unmounted);
  `over_diff` does not read it. The repository view is `hidden` under
  Settings, so no one sees it. Fix: `&& !prefs.shown.get()` in
  `diff_clearance` (`DiffInsetSettingsOff.cfg` passes).

- **SidebarFocusWalk: fixed in the code** (perf pass 0.1.8, fix round 3).
  `Walk::focus_key` puts the keyboard on the section's header when the row
  has to be scrolled to, and `focus_when_made` waits there (`after_answer`,
  then a 16 ms timer per frame) until the cell has its row. Every newer
  `focus_key` and the header losing the keyboard (a click elsewhere, the
  filter, Tab out, another section: `on_focus_out` in `Walk::new`) bump
  `FOCUS_ASKED`, which ends the wait; so does the section being folded, and
  a cap of `MAX_HOPS` (120) frames, which leaves the keyboard on the header.
  This is the model's `Guarded = TRUE` (rerun: `SidebarFocusWalk.cfg` exits
  0, 366 distinct states; `SidebarFocusWalkAsWritten.cfg`, the code before
  the fix, exits 12 on `NoSteal`). The model keeps `MaxTries` for the cap.

- **InsightsTips: a branch tip that git did not return is filed as "no
  tip" for the session** (minor; Insights 2 re-review round 2, uncommitted
  on `ea8b998`). `update_refs` asks `read_tips` for the snapshot's missing
  shas, but `read_tips` runs `git for-each-ref refs/heads refs/tags`, which
  reads the refs as they are when git runs; every asked sha it does not
  return is filed `None` in `Insights.tips` and never read again. A branch
  that was at that sha (the snapshot was behind the disk when the page
  opened, or the branch moved while the read ran) and later points there
  again (`git reset --hard HEAD@{1}` after an amend, `git branch x <sha>`)
  counts in Local branches but has no row, and is out of Stale; a tag so
  filed leaves "Reading tags…" for good. Any error of the read does the
  same to every asked sha (`result.unwrap_or_default()`).
  `InsightsTipsAsWritten.cfg`, exit 12 on `RowsNow`: Open (branch at 1,
  read asks 1), Move(2), ReadGit returns {2}, ReadLand files 1 None,
  Refresh, Move(1). Fix: read the asked shas themselves (`git log
  --no-walk --stdin` or `cat-file --batch` with the same fields), and on
  an error leave them unknown and retry on the next snapshot change
  (`InsightsTips.cfg` passes).

- **InsightsLines: Try again after a failed line count, while a read for a
  new key runs, files the old statistics' lines under the new key**
  (blocker; Insights 2, uncommitted on `ea8b998`; fixed in re-review round
  2: `retry_lines` uses `shown_key`, the key of the statistics shown).
  `InsightsLinesAsWritten.cfg` (round 1's code), exit 12 on `DoneTrue`:
  ReadLand(1), LinesLand fails, Choose(2), RetryLines, LinesLand(k 2,
  src 1). `InsightsLines.cfg` (the code now) passes.
- **InsightsRefs: Branches and tags was cached with the statistics by
  HEAD's commit, so it was not "of the repository now"** (blocker; Insights
  2; fixed in re-review round 2: `Insights.refs` is rebuilt from the
  snapshot's refs on every snapshot change, the current-branch mark is a
  tracked `snapshot.head`). `InsightsRefsAsWritten*.cfg` (round 1's code),
  exit 12 on `RefsNow`; `InsightsRefs.cfg` (the code now) passes. The tips
  read the fix adds is `InsightsTips`, above.

- **GraphInkBranch: a feature newer than the trunk's tip paints the trunk
  below their branch point in the feature's hue** (blocker; Graph colors,
  uncommitted on `e6e257d`; fixed in re-review round 2). `graph::layout_kinds` gives a commit several
  lanes wait for the lowest of them, and `graph::inks` carries that lane's
  strand on (`state.strands[lane]`); the other lanes end. When a feature
  tip is newer than `develop`'s, the feature opens lane 0 and `develop`
  lane 1; at the develop commit both wait for, lane 0's `feature/z` strand
  (rank 1) goes on and `develop` (rank 0) ends, so every trunk commit
  below is `feature/z`'s hue for the rest of the history.
  `GraphInkBranchJoin.cfg`, exit 12 on `TrunkIsLaneZero`: Tip(f1) in lane
  1, Tip(develop) in lane 2, Join({1, 2}) keeps f1. Reproduced in Rust
  (scratch copy): `z(feature/z)->x`, `d(develop)->x`, `x->base`: nodes
  `[2, 0, 2, 2]`, the trunk's `x` and `base` in feature/z's hue. Fix: at a
  live lane, take the best-ranking strand among `row.lane` and
  `row.merges_in & !row.dashed` (`GraphInkBranch.cfg` passes; the scratch
  copy passes all 235 lib tests with it). Fixed in re-review round 2:
  `inks` takes the best-ranking live strand among `lane` and
  `merges_in & !dashed`; the code now matches JoinBest = TRUE, and a
  three-way probe (`z(feature/z)`, `y(feature/y)`, `d(develop)` -> `x`)
  gives nodes `[2, 1, 0, 0, 0]`.

- **GraphInkBranch: a merge subject naming the trunk ranks 2, so a branch
  ref lower down recolours trunk commits** (minor; same change). `git pull`
  on develop makes `Merge branch 'develop' of ... into develop`; its second
  parent has no ref, so the fork-out strand is named `develop` by
  `merge_branch` at rank 2 (`lane-0`). A commit further down that lane with
  any branch ref (a `release/1` cut there) ranks 1 and renames it.
  `GraphInkBranchSubject.cfg`, exit 12: Tip(develop), Fork(1, develop,
  subject), Ref(2, f1). Reproduced in Rust: nodes `[0, 0, 0, 4, 0]`, the
  trunk's `r2` in release/1's hue. Fix: rank the trunk's name 0 from a
  subject too (`rank: if trunk == Some(name) { 0 } else { 2 }`). Still open in
  re-review round 2 (same probe, nodes `[0, 0, 0, 4, 0]`; the code is
  `GraphInkBranchSubject.cfg`, exit 12).

- **WorktreePass: every operation, tab switch and page forces a status pass**
  (major; worktree WIP rows, uncommitted on `6eaca9a`; fixed in review round 2: `Origin::Refresh`, `Store::reread`, `WorktreePass.cfg` exit 0). `refresh_focusing`
  calls `worktree_pass(origin == Origin::User)`, and `Origin::User` is not
  only the toolbar's Refresh: `Store::shown` (every tab switch),
  `load_more` (every page while scrolling), each operation's own read
  (`start`, e.g. staging a file), a background fetch's read, Dismiss and
  Try again. Each starts a pass over every candidate, or queues one more
  if one runs, ignoring the 30 s bound (on crepe, 83 `git status` runs,
  about 15 s of git). `WorktreePassAsWritten.cfg`, exit 12 on `Throttled`:
  Refresh starts a pass; the user stages a file while it runs; its read
  sets `again`; the pass ends and a second one starts at once for the same
  HEADs. Fix: force only from `Store::refresh` called by the toolbar /
  Cmd-R (and the setting turned on), e.g. an `Origin::Refresh`.

- **WorktreePass: a worktree's row stays on the commit it left** (major;
  same change; fixed in review round 2: `p.again |= force || key != p.key`, follow-up `worktree_pass(asked)`). While a pass runs, `worktree_pass` keeps a request only if
  forced (`p.again |= force`). `WorktreePassAsWrittenStale.cfg`, exit 12
  on `OnHead`: a pass starts with W on h1; W commits (its branch's ref
  moves, so the watcher's signature changes); the watcher's read applies
  with W on h2 and calls `worktree_pass(false)`, which is dropped; the pass
  ends and W's row hangs on h1 with `on h1`, and no read follows until
  something else changes. Fix: in the running branch, also set `again`
  when the key differs from `p.key`, and rerun with `worktree_pass` of
  whether a Refresh asked (`WorktreePass.cfg` passes;
  `WorktreePassNoKeyAgain.cfg` shows the key rerun is needed).

- **WorktreePassGone: a removed worktree's row comes back and stays**
  (major; worktree WIP rows, review round 2). When an applied read finds no
  listed candidate, `worktree_pass` clears `wips` and returns without
  touching `WipPass`; a pass already running then lands and sets `wips` to
  its result, with W's row. `WorktreePassGoneAsWritten.cfg`, exit 12 on
  `OnList`: a read sees W on h1 and starts a pass; W is removed (`git
  worktree remove`); the watcher's read applies with no candidates and
  clears `wips`; the pass (which read W's status before it went) lands and
  W's row is back, with nothing to clear it until another read applies.
  Only when W was the last listed candidate (otherwise the key changes and
  `again` reruns). Fix: in the empty branch, when `p.running`, set `again`
  (and `p.key = key`), so the follow-up takes the empty branch
  (`WorktreePassGone.cfg` passes). Fixed in round 3 (`again = true`,
  `key = []` while running; `WorktreePassGone.cfg` exit 0).

- **WorktreePassReturn: a worktree that comes back keeps no row** (minor;
  review round 3). The empty-candidates branch forgets `WipPass.key` only
  while a pass runs. With none running, the key stays the last pass's.
  `WorktreePassReturnAsWritten.cfg`, exit 12 on `OnList`: a pass lands with
  W's row on h1; a read applies whose `git worktree list` failed
  (`worktrees.unwrap_or_default()`) or whose listed commits miss h1, and
  the empty branch clears `wips`; the next read lists W on h1 again, the
  key equals `p.key` and the last pass began under 30 s ago, so no pass
  starts. W, still dirty, has no row until a read applies after 30 s (the
  watcher reads only on a change) or the user presses Refresh. Fix: in the
  empty branch always set `p.key = Vec::new()` (or `p.started = None`)
  (`WorktreePassReturn.cfg` passes). Fixed in round 4: the branch clears
  `key` and `started` whether or not a pass runs
  (`WorktreePassReturn.cfg` exit 0).

- **`taskpolicy -b` makes `git status` miss its 5 s limit** (major; review
  round 2, not a model: timed on crepe's 83 worktrees, 4 at a time as the
  pool). Plain: 7-8 s wall, none over 5 s. `taskpolicy -b`: 268 s wall with
  11 over 5 s (some about 200 s), then 29 s wall with 3 over 5 s.
  `taskpolicy -c utility`: 7 s wall, none over 5 s. A status killed at the
  limit keeps the last count, or no row if it never had one, so a dirty
  worktree can never get a row. Fix: `-c utility` (or no policy) instead of
  `-b`. Fixed in round 3 (`-c utility`; a worktree with no previous count
  gets 4 x the limit). Re-timed on crepe's 82 worktrees, utility, 4 at a
  time: 9 s wall, slowest status 3.8 s.

- **WorktreeReadLimit: a worktree read before gets 20 s again after it
  leaves the candidates** (minor; review round 5). `read_worktree_wips_with`
  returns `read` filtered to this pass's candidates, and `WipPass::land`
  replaces `WipPass.read` with it. `WorktreeReadLimitAsWritten.cfg`, exit 12
  on `FirstOnly`: a pass reads worktree a to the end; a's HEAD falls off the
  listed commits (or `git worktree list` misses it) and a pass over b
  stores `read = [b]`; a is listed again and its status gets 20 s, though it
  was read before. Fix: keep the earlier paths (prune to
  `snapshot.worktrees`' paths, not the listed candidates), e.g. in `land`
  union the returned paths with the kept ones; the brief's "pruned to the
  current candidates" sentence changes with it (`WorktreeReadLimit.cfg`
  passes).

- **WorktreeKeyStep: Down at the end is used up by a worktree row**
  (minor; same change; still open in review round 5: `follow_pages` still tests `len > at`, `WorktreeKeyStepAsWritten.cfg` exit 12). `follow_pages` applies a waiting step once
  `with_listed` is longer than `at`, and a status pass that weaves in a
  worktree row makes it longer with no new page. The step then goes from
  the anchor one down, clamped to the anchor itself, and is cleared: the
  page lands and nothing moves (`WorktreeKeyStepAsWritten.cfg`, exit 12
  on `StepMoves`). A row going away while waiting makes the landed page
  look short (on the last page the step is let go). Fix: wait until a
  commit follows the anchor (`row_of(anchor)` + 1 < len, past worktree
  rows), not on the length (`WorktreeKeyStep.cfg` passes).

- **FileHistoryReturn: Back from the file view to an invisible diff**
  (major; fixed in review round 2). `DiffMotion::rest` on `Return::Still`
  clears `closing` and sets opacity 1 / TranslateX 0 (nsh's
  `AnimatedValue::set` stops the running exit, which resolves its await
  unfinished; the close task then finds `closing` None and does not close).
  `FileHistoryReturn.cfg` (`Fix = TRUE`) is now the code, exit 0;
  `FileHistoryReturnAsWritten.cfg` models round 1, exit 12.

- **FileHistorySeek: Blame names a commit it does not show** (major; fixed
  in review round 2). `Inspect::blame_target` blames the selected row, else
  `at` (the opening commit, unlisted), else HEAD; the Blame arm waits while
  `seeking`. `FileHistoryBlameAt.cfg` exit 0, `FileHistoryBlameAtRound1.cfg`
  exit 12 (`NeverHeadUnderX`). `FileHistorySeekBlame.cfg`'s `BlamedRev` is
  the round-1 rev and no longer the code.

- **FileHistoryBlameAt: Blame left loading after a failed re-read**
  (minor; review round 2; fixed in round 3: `read_file_log`'s `Err` branch
  clears `seeking`, `FileHistoryBlameAt.cfg` checks `BlameNotStuck` and
  passes, `FileHistoryBlameAtStuck.cfg` models the old code, exit 12). A page read for X is in flight, the watcher's
  `reread_file_log` restarts `log_stop`, the re-read fails with a list
  shown: `read_file_log`'s `Err` branch returns without clearing `seeking`,
  so the Blame arm returns early for good and the pane shows Loading beside
  the note's Try again (`FileHistoryBlameAtStuck.cfg`, exit 12). Fix: clear
  `seeking` in that branch (as `file_log_more`'s error does), or keep
  `seeking` only while a read is in flight.

- **CommitPaneFollow: pressing a file in the Commit pane empties it**
  (major; review round 3; fixed in round 4: `switch_file` sets `origin`
  to the commit read before its batch, `CommitPaneFollow.cfg` is now the
  code, exit 0; the AsWritten configs model the old code, exit 12, and
  `the_commit_pane_keeps_its_commit_when_the_file_changes` fails without
  the line). Opened from the history (`origin` None), or on
  a row other than the one opened from, pressing another file in the
  Commit pane's CHANGED FILES runs `switch_file`: `log` goes Loading, so
  `selected()` is None, and `commit()` falls back to `origin`, which does
  not name `at`. The pane's body is replaced by an empty view (the pressed
  row and the keyboard focus on it go), and when the list lands the
  details are read again (Loading) and the body rebuilt, rising
  (`CommitPaneFollowAsWritten.cfg`, exit 12 `KeepsCommit`;
  `CommitPaneFollowAsWrittenReread.cfg`, exit 12 `NoReread`). The test
  covers only the commit the view was opened from, where `origin` holds
  it.

- **FileHistorySeek: the middle leaves the commit being read** (minor).
  The first read fails (`given_up` keeps `at` = X, `seeking` false); Try
  again lands without X on its page and selects the newest commit, whose
  diff replaces X's. X never listed, a watcher re-read (HEAD moved) does the
  same (`FileHistorySeekStays.cfg`, exit 12, `StaysOnIt`). Fix: keep a
  `from` commit as `at` in `read_file_log` while it is `FileOpen.from`'s,
  or set `seeking` again in `retry_file`.

- **AvatarCache: portraits lost past AVATARS_MAX** (fixed in graph-bands
  fix round 3; `AvatarCacheAsWritten.cfg`, exit 12 on `Portrait`).
  Past 4096 e-mails the map was cleared, but the commits already answered
  kept their checks and were not asked again, so their nodes showed
  initials until a fetch or push. Fix: past the bound only the authors of
  the listed rows are kept (`evict_avatars`), as the checks are kept for
  the listed rows; an evicted author's next commit in view is asked again
  with its checks. `AvatarCacheEvict.cfg` passes.

- **StashReach: a connector only to a base within 200 rows** (fixed in
  graph-bands fix round 3: the cut is gone). On crepe every listed base is
  thousands of rows below its stash, so the cut left all 29 standing alone.
  A stash now connects whenever its base is among the loaded rows, and only
  one whose base is not loaded stands alone (no lane to the bottom edge).

- **ZoomSettle: a zoom step can glide the history's columns** (minor;
  `ZoomSettleAsWritten.cfg`, `ZoomSettleAsWrittenTwoPresses.cfg`,
  `ZoomSettleAsWrittenSlow.cfg`, exit 12 on `NoGlideOnZoom`). `settling` is
  set by every step and cleared by every step's 150 ms timer, with no
  generation. A step's layout that lands after an earlier step's timer
  (two presses about 120 to 150 ms apart, or ⌘= held across 80 % to 150 %
  with a layout over about two frames, or any layout slower than 150 ms)
  sees `settling` false and calls `controls::glide(BASE)`. `choice`'s
  100 ms `settle` (Settings' fill) has the same shape
  (`ZoomSettleChoiceAsWritten.cfg`). Fix: drop the timers; in `on_layout`
  keep the zoom the last width was laid out at and glide only when it is
  unchanged (`ZoomSettle.cfg` passes); in `choice`, the same against the
  frames' zoom.

- **ZoomAnchor: a step from a partly scrolled history moves it by a row**
  (minor; `ZoomAnchorAsWritten.cfg`, exit 12 on `TopKept`). `visible` holds
  the rows in full view (threshold 1.0), so the re-scroll puts the second
  row at the top and the partly shown top row goes. nsh's list already keeps
  its first visible row on the size change. Fix: anchor the first row in
  view and its cut (scaled by z_new / z_old), or drop the re-scroll after
  checking nsh keeps it (`ZoomAnchor.cfg` passes).

- **StashLanes: a merge after a stash takes the stash's lane** (fixed in
  e1f2c7f: the fork loop skips `dashing` lanes, so `StashLanesFix.cfg` is
  the code; major when open;
  `StashLanes.cfg`, exit 12 on `AllTheWay`). A stash on feature's tip b,
  made after b was merged into main by m, is woven above m. At m the fork
  loop looks for any lane waiting for b, finds the stash's, and forks into
  it, clearing its dashed bit; b then takes that lane as a plain one. The
  stash and its base sit on one lane, its line is dashed only down to m
  and solid below, and nothing turns in at b. Fix: in the fork loop, reuse
  only a lane not in `dashing`
  (`(0..lanes.len()).find(|&i| lanes[i] == Some(parent) && dashing & bit(i) == 0)`);
  `StashLanesFix.cfg` passes.

- **StashRows (fixed in the review round)**: a key step across a page end
  landed on the wrong row once the page wove stashes in above it, and a
  sidebar press paged on for a stash no longer listed
  (`StashRowsAsWritten.cfg`, `StashRowsAsWrittenScroll.cfg`, which model
  the code before). `StashRows.tla` models the earlier hold-back
  placement; `StashRowsByTime.tla` models placement by time and passes
  `PageAppends` and `NoPagingForGone` on the code (`StashRowsByTime.cfg`).

- **StashRowsByTime: a sidebar press's page walk scrolls the history away
  from a row the user picked meanwhile** (fixed in the stash-graph fix
  round: `select` and `select_stash_row` let `pending_scroll` go;
  `StashRowsByTimeCode.cfg` passes `RevealNoYank`, 16017 distinct states;
  `StashRowsByTimeYank.cfg` models the code before and exits 12). The sidebar's press on a stash older than
  every loaded row sets `pending_scroll` and pages on (one full
  `git log` of 2000 more commits per page). The user leaves the diff and
  presses a commit row (or ↓): `select` lets `Marks.pending` go but not
  `pending_scroll`. When the page reaching the stash's time lands,
  `follow_pages` sets `focus().reveal` to the stash and the history jumps
  to it, away from the selected commit.

- **StashRowsByTime: a waiting ↓ is used up by an older load that wove a
  new stash in** (minor; `StashRowsByTimeLost.cfg`, exit 12 on
  `StepLands`). A `git stash` in a terminal starts a watcher load at the
  old limit; ↓ on the last loaded row waits (`at` = rows, anchor = the
  last row) and asks for a page; the watcher's load lands first (newer
  than the last applied), its stash row goes in at the top, the rows now
  outnumber `at`, and `follow_pages` applies the step from the anchor,
  which is still the last row: the clamp selects it again and the step is
  gone before the page lands. The same happens with a new commit at the
  top (before this change too). Fix: apply only when the anchor has a row
  below it or nothing more follows (`BelowCheck`). Still open after the
  stash-graph fix round (`StashRowsByTimeCodeLost.cfg`, exit 12).

- **StashRowsByTime: a waiting key step overrides a later sidebar stash
  press** (minor, before this change too; `StashRowsByTimeOverride.cfg`,
  exit 12 on `StepNoOverride`). `select` and `select_stash_row` let
  `Marks.pending` go; `select_stash` (the sidebar's press) does not, so
  the page landing selects the commit below and `select` closes the stash
  diff the press just opened. Fix: `select_stash` sets `pending = None`
  (`PressClearsStep`). Still open after the stash-graph fix round
  (`StashRowsByTimeCodeOverride.cfg`, exit 12); `select_stash` also keeps
  `pending_reveal` (not modelled), so a branch press waiting for its page
  replaces a later sidebar stash press the same way.

- **TakeConfirmWindow: an edit landing between the check and the take is
  replaced with no confirm** (major; rigor review of everyday git part 2,
  third round). `confirm_take` asks `edited_since_stop` on one blocking
  task; `take_file` runs `checkout --<side>` on another, queued later
  through `run_then` (behind a background fetch's stop when one is in
  flight). Nothing ties what the check read to what the checkout
  overwrites (`TakeConfirmWindow.cfg`, exit 12). `take_region` already
  guards the same gap by comparing the diff shown inside the work
  closure. Fix: return the blob id hashed by the check, pass it to
  `Store::take_file`, and in `operation::take_file` re-run `hash-object`
  first and refuse with the "changed since" sentence when it differs
  (`TakeConfirmWindowRecheck.cfg` passes).

- **BranchDeleteWindow: the confirmed delete compares only the branch's
  tip at the moment it deletes** (minor; rigor review of everyday git
  part 1's second fix round). `Confirmed::delete` reads the three tips,
  runs `git worktree list`, then `git update-ref -d refs/heads/<name>
  <tip>`. A terminal git moving HEAD or the upstream between the read and
  the delete changes the count the user confirmed without failing the
  compare (`BranchDeleteWindow.cfg`, exit 12 on `ForceNamed`). Rare (a
  few ms) and recoverable from the reflog of HEAD or the remote-tracking
  ref. Fix: one ref transaction, `git update-ref --stdin` with `start`,
  `verify HEAD <head>`, `verify refs/remotes/<upstream> <oid>` (or
  `verify ... 0{40}`-style absence when there was none), `delete
  refs/heads/<name> <tip>`, `commit` (`BranchDeleteWindowAtomic.cfg`
  passes).

- **StashById: the stash is looked up, then acted on by a second git**
  (minor; see the `StashById` row; `StashById.cfg` exits 12). Still open
  in the fix round.

- **UndoGo: Undo's HEAD check and its move are two git processes**
  (minor; found in the rigor review of the safety batch). `Step::go` runs
  `Position::read`, then `git reset --keep|--soft|--mixed <to>` or `git
  checkout`. A commit made outside githago between them is reset over
  (it stays in the reflog; `--keep` still refuses to touch changed
  files) (`UndoGo.cfg`, exit 12 on `NoBlindMove`). Fix: move the ref with
  a compare-and-swap, `git update-ref -m "githago undo" HEAD <to> <from>`,
  then bring the index and work tree along (`UndoGoAtomic.cfg` passes).

- **PromptInert: the leaving card is inert only while the store has no
  dialog** (minor; found in the review of the inert-card round). The card's
  `leaving` is `store.prompt.with(Option::is_none)`, not "the store's
  dialog is not this card's". If a new dialog B is asked while A's card
  is still leaving and `prompt_layer`'s effect has not yet swapped the
  card, A's card is live again: its Confirm would close B and run A's
  `on_confirm` (`PromptInertLate.cfg`, exit 12 on `LeavingInert`). nsh-core
  0.6.1 runs the effect in the same turn as `Store::ask` (outside a
  `batch`), so no input can land in between and the code passes
  (`PromptInert.cfg`); the guard rests on that ordering. Hardening: compare
  the card's prompt with the store's (`Rc::ptr_eq` on `on_confirm`, or an
  id on `Prompt`) for `leaving` and in `confirm` (`PromptInertMine.cfg`
  passes with effects late).

- **CommitLanding: the drop-in can play for a commit the user did not
  make** (minor; found in the review of the redesign). `landing` holds the
  newest commit *before* the Commit and plays for any other id at row 0.
  If row 0 does not change after it is set (a load that read the new
  commit was applied before `done` ran, or row 0 is scrolled out of the
  virtual list), it lingers, and a later pull or commit made elsewhere
  plays the drop-in (`CommitLandingAsWritten.cfg`, exit 12). Fix: record
  the id the op made and play on equality (`CommitLanding.cfg` passes),
  or clear `landing` when the load after the Commit is applied.

- **InProgress: `NoStaleBanner` cannot fail** (minor; model). The ghost
  `stale` is never set to TRUE by any action, so the invariant holds
  whatever `Apply` does: a copy whose `Apply` applies every read (no
  generation check) still passes it. `Loads::finish` is covered by
  `StoreRefresh` and `Watcher` (`WatcherNoGeneration.cfg`), so the code is
  not in doubt; the row's claim for this model is. Fix: set `stale' = l.gen
  < applied` in an `Apply` that applies, and keep a mutation without the
  check.

## Resolved findings

- **0.1.51: a keystroke in Filter worktrees reopens a folder closed
  under the branches' query, and the reverse** (minor; fixed in 0.1.52;
  `SidebarFoldersAsWritten.cfg` keeps 0.1.51 and exits 12 on
  `FoldersRight`). `Store::follow_query` tracked `filter` and
  `worktree_filter` in one effect and emptied all of `query_closed`.
  Fixed in 0.1.52: `folders` and `query_closed` are a signal per list
  (`RefTree::index`), and `follow_query` is an effect per query, the one
  on `filter` emptying LOCAL's, REMOTE's and TAGS' `query_closed`, the one
  on `worktree_filter` Worktrees'. `SidebarFolders.cfg` (the code) passes,
  13,453 distinct states; headless:
  `sidebar_tree::a_keystroke_in_filter_worktrees_keeps_a_folder_closed_under_the_branches_query`.

- **0.1.46: a remote-tags read that started before githago's push or delete
  lands after it** (minor; fixed in 0.1.48; `RemoteTagsCacheAsWritten.cfg` keeps 0.1.47
  and exits 12 on CacheTrueAfterOwn). The read is outside the busy gate and replaces
  `by_remote` whole. The first tag menu warms it; the user deletes "here
  and on origin" (offered while Unknown) before it lands; it lands with
  origin's v1. After Undo, the menu shows "Push v1 to origin" ticked and
  disabled, and the alert says origin has it, until the next fetch's read.
  The same happens after a fetch, whose read runs beside the op that waited
  for it. Fixed in 0.1.48: `note_remote_tag` bumps `RemoteTags.notes`;
  `read_remote_tags` takes the number as it starts, and a read whose number
  is stale when it lands drops what it read and reads again (clearing
  `again`, which that read answers). `RemoteTagsCache.cfg` (the code,
  `Gen = TRUE`) passes, 728 distinct states.

- **0.1.46 round 2: "Delete here and on <remote>" against a remote without
  the tag shows an error with only git's text** (minor; a code path; fixed in 0.1.47).
  `confirm_delete` offers the remote delete when the cache is Unknown; the
  lease on an absent tag is refused with "stale info" (the
  "remote ref does not exist" arm of `TagOp::DeleteRemote` cannot be reached
  with a lease). `Store::delete_tag` keeps only what follows the first blank
  line of the error, so the bar reads "Deleted here; couldn't delete on
  origin." then "! [rejected] (delete) -> v1 (stale info)", without
  `DeleteRemote`'s own sentence, for a tag origin never had. Fix: keep
  DeleteRemote's sentence in the warning, and treat "the remote has no tag of
  the name" (an `ls-remote` before the push, or the cache saying absent) as
  done there. Fixed in 0.1.47: on "stale info" `DeleteRemote` reads
  `ls-remote --tags --refs -- <remote> refs/tags/<name>`; empty means there
  is nothing to delete there, so it is done (and the cache notes the tag
  absent); otherwise its sentence ("<remote> has a different <name> than the
  one deleted here. Nothing was deleted there.") follows "Deleted here;
  couldn't delete on <remote>." in the bar, with git's detail after. The
  unreachable "remote ref does not exist" arm is gone.

- **0.1.46: "Delete here and on <remote>" deletes the remote's tag, then says
  "Nothing was deleted"** (major; fixed in re-review round 2, 2026-12-28: local compare-and-delete first, then the leased remote delete; `TagDelete.cfg` passes; `TagDeleteAsWritten.cfg`, exit 12 on
  HonestError). `Store::delete_tag` runs `TagOp::DeleteRemote` first and the
  local compare-and-delete second. When the local tag moved after the menu
  read it (`git tag -f v1` in a terminal), the remote's v1 is gone, the
  local delete is refused with "v1 moved since the menu opened. Nothing was
  deleted.", no undo step is recorded and `note_remote_tag` does not run.
  Reproduced with git (scratch repo): `push --delete` exit 0, `update-ref
  -d` exit 1, remote empty. Fix: the local compare-and-delete first, then
  the remote delete; on a remote refusal keep the local step and say
  "Deleted here; couldn't delete on <remote>" (`TagDelete.cfg` passes).

- **0.1.46: the remote delete removes another tag of the name** (major; fixed in re-review round 2, 2026-12-28: `--force-with-lease=refs/tags/<name>:<oid>` and `Has(other)` offers no remote delete;
  `TagDeleteAsWrittenOther.cfg`, exit 12 on RemoteOnlyItsOwn). The alert says
  "<remote> has it too" for any `RemoteTag::Has(_)` (and offers the delete
  when Unknown), and `git push --delete` removes whatever the remote holds,
  for example a published release tag of the same name whose local copy
  was retagged. The Push item already tells "<remote> has a different v1".
  Fix: `git push --force-with-lease=refs/tags/<name>:<oid> --delete`
  (checked with git: refused with "stale info" when the remote holds
  another object), and the alert's wording for `Has(other)`.

- **0.1.44: File can stay on its skeleton with the text read and nothing in
  flight** (minor; fixed in 0.1.45; `FileTextShows.cfg` keeps 0.1.44 and exits 12 on `Shows`). The body is
  built again only when `text` or `text_of` changes value; `text_key` is
  a `Stored`. A read of f at r1 is in flight (f opened in File from r1's
  diff); another file is opened and then f again from a place with no
  commit (`at` None, so no read and `text_key` None after `reset_text`);
  the old read lands with `text_read`'s number, puts `(r1, f)` back in
  `texts` and sets `text_of` and `text`: `text_stale()` (`of.is_some()`,
  key None) draws the skeleton, as it should. Then f's FILE HISTORY lands
  and selects r1: `read_text` finds `(r1, f)` in `texts` and writes the
  same `text_of` and `text`, which notify nothing, so "Loading file" stays
  with nothing in flight until something else builds the body (a step, a
  display switch). The same follows a File read left in flight across a
  display or lens switch (the body built stale) and a step back to the
  version still in `texts`. Both need a read in flight across two user
  steps. Fixed in 0.1.45: `Inspect.text_asked` is a tracked copy of
  `text_key`, and `file_body` reads it only in the arm that draws the
  skeleton for a stale text, so that body is built again when the key comes
  back to `text_of`; a body drawing a code view does not track it, so §5.1
  (the text shown stays while a read runs) holds. `FileText.cfg` (the code,
  `KeyWakes = TRUE`) passes all five.

- **0.1.43: the File display builds its code view again on a FILE HISTORY
  page or re-read** (major; fixed in 0.1.44: `text` is a PartialEq
  `signal`; `FileTextAsWrittenPlace.cfg` (0.1.43) and `FileTextNever.cfg`
  exit 12 on `KeepsPlace`, `FileText.cfg` passes). `follow_text` reads
  `Inspect::selected()`, which reads `Inspect.log`; a page landing or
  `reread_file_log` reruns it, `read_text` finds the same (revision, path)
  in `texts` and writes `Inspect.text` again. With `SignalEquals::Never`,
  `file_body`'s `dynamic` made a new `Editor`, back at line 1, with the
  same text.

- **0.1.43: the File display can show the previous file's text** (minor;
  fixed in 0.1.44 by `text_of` and `text_stale()`, not by bumping
  `text_read`; `FileTextAsWritten.cfg` (0.1.43) exits 12 on `OwnFile`,
  `FileText.cfg` passes). `reset_text` sets `text` to Loading but does not
  bump `text_read`, so a read of f in flight as g opens lands with the
  newest number. 0.1.44 records the (revision, path) of the text in
  `text_of` and draws the skeleton for a text that is not the one asked
  last. The guard as first written, `k.is_some() && k != of`, missed the
  case where nothing is asked yet (g opened with no `at`, its list still
  read): f's text landed with `text_key` None and was drawn under g
  (`FileTextAsWrittenKeyGuard.cfg`, exit 12 on `OwnFile`, 4 states); the
  code's `of.is_some() && k != of` counts it as stale.

- **0.1.39: a tab change drops the caret of a filter field to nothing**
  (major, round 1; fixed in round 2; `SidebarTabFocusAsWritten.cfg`, exit 12 on `NeverHidden`). `show`
  moves the keyboard to the chosen tab only when `within` holds, and
  `within` is the `panels` element's focus-in/out: the filter row sits
  outside it. With the caret in Filter branches (⌥⌘F), ⌥⌘2 or a press on
  another tab hides that field and nsh's `drop_focus` gives the keyboard
  to the window's root. Checked headless in a scratch copy: after ⌥⌘F then
  ⌥⌘2, → did not move the strip (it does when the strip has the
  keyboard). Fix: put the filter row under the element `within` watches
  (or a second ref ORed in), so the chosen tab takes the keyboard
  (`SidebarTabFocus.cfg`, passes).

- **0.1.39: with a Stashes filter, a Drop puts the keyboard on the wrong
  stash** (major, round 1; fixed in round 2 by the `local_rows` rule; `StashDropFocusAsWritten.cfg`, exit 12 on `NextShown`).
  `stash_op_focusing` takes `at` from the whole `snapshot.stashes`, and
  `stash_list` looks it up in the filtered `stashes`
  (`at_or_last(&keys, at)`). Stashes "other", "keep one", "keep two",
  "keep three", filter "keep", Drop "keep one" (`at` = 1): the keyboard
  lands on "keep three", skipping "keep two" (headless, scratch copy). A
  further ⌘⌫ then asks to drop a stash the user did not look at. Fix:
  map by id, as `local_rows` does for `LocalAt` (`StashDropFocusSkip.cfg`
  passes) or, robust to a push elsewhere mid-drop, keep the shown ids at
  the drop (`StashDropFocus.cfg` passes; `StashDropFocusSkipPush.cfg`
  shows the index rule failing then).

- **0.1.39: a ⌥⌘F wish can outlive its show** (minor, round 1; fixed in round 2;
  `SidebarTabFocusBatch.cfg` / `SidebarTabFocusLate.cfg`, exit 12 on
  `NoStaleFilter`). `filter_wanted` is cleared only by the Branches
  field's `on_layout` with a height. ⌥⌘F then ⌥⌘2 handled in one turn
  (the field never laid out), or a layout event heard after a later key,
  leaves it set; the next time Branches shows (a press, ⌥⌘1) the caret
  jumps into Filter branches, or into the hidden field from a stale event.
  Not reproduced (needs two keys in one turn). Fix: clear `filter_wanted`
  in `show` (`SidebarTabFocusBatchClear.cfg`, `SidebarTabFocusLateClear.cfg`
  pass).

- **Search without scopes (0.1.17): a newer keystroke stopped one of the
  three walks** (blocker, round 1; fixed in round 2). `Hits::begin` gave the
  run's one `Stop` to three `git_stream` walks, and its single
  `Stopping.group` slot held only the last spawned, so `Search::next`
  terminated one walk. Now the id filter and each walk run under
  `stop.child()`: `SearchStop.cfg` passes, `SearchStopAsWritten.cfg` (the
  round-1 code as a mutation) exits 12, and a scratch test on crepe saw 0 of 3
  walks left 50 ms after the stop. Not done (optional): a walk's failure does
  not stop its siblings, so after `first()` errs the other walks run to their
  end, unread.

- **FileViewReread: a failed re-read leaves FILE HISTORY loading, or
  nothing selected** (major; rigor review of the FileViewRefresh fix).
  `read_file_log(true)` returns on any error (`if reread && result.is_err()
  { return; }`). Opened while the watcher applies a read that moved HEAD,
  `reread_file_log` stops open_file's read (`restart(log_stop)`), and a
  failed re-read leaves `Load::Loading` with no Try again
  (`FileViewReread.cfg`, exit 12, `NotStuck`). The work in progress
  selected and committed, `follow_file` sets `at` None and a failed re-read
  never selects a row (`FileViewRereadSelected.cfg`, exit 12). Fix: keep
  the list on a failure only when it is `Load::Ready` (else set `Failed`),
  and with `at` None select the first entry (`FileViewRereadFix.cfg`
  passes). Fixed as suggested (`Store::read_file_log`, the failure shown
  in the pane's note with Try again); `FileViewRereadFix.cfg` is the code
  and exits 0, `FileViewReread.cfg` and `FileViewRereadSelected.cfg` exit
  12; `tests/file_history_reread.rs`.
- **FileViewRefresh: FILE HISTORY is read once, so a commit made while it
  shows is missing, and the work in progress goes to the wrong commit**
  (major; rigor review of finding things' fix round). `read_file_log` runs
  only from `open_file` and `retry_file`; `refresh_focusing`'s apply reruns
  the search and the seek but nothing of the file view. With the work in
  progress selected, a commit of the file (a terminal's, seen by the
  watcher) makes `follow_file` select `log.first()`: the commit before the
  user's, with its diff and blame, and the new commit is not listed until
  the view is opened again (`FileViewRefreshAsWrittenWip.cfg`, exit 12). A
  commit landing between open_file's read and its landing leaves the list
  short the same way (`FileViewRefreshAsWritten.cfg`, exit 12). Fix: in the
  apply, while the file view is open and HEAD (or the file's change) moved,
  call `read_file_log` again; with the work in progress gone, set `at` to
  `None` so the landing selects the newest commit (`FileViewRefresh.cfg`
  passes). Fixed as suggested (`Store::reread_file_log`); `FileViewRefresh.cfg`
  is the code and exits 0, the two AsWritten configs exit 12;
  `tests/file_history_commit.rs`.
- **HistoryKeyStep: a key's step waiting for a page lands in another list**
  (blocker; rigor review of finding things). `wait_for_page` keeps
  `(step, count)` in `Marks.pending`; nothing but `select` lets it go.
  `close_search`, `run_search` and `land` swap the listed rows (history <->
  results, one query's results -> another's) under it, and `follow_pages`
  applies the step as soon as whatever is listed grows past `count`
  (`HistoryKeyStepAsWritten.cfg`, exit 12). Fix: keep the list's identity
  with the step (the shown `Results.generation`'s query, or the history)
  and drop it when it differs, or clear `pending` in `run_search` and
  `close_search` (`HistoryKeyStep.cfg` passes). Fixed in its review round: `Marks.pending`
  (`KeyWait`) keeps the list (`None` the history, else the results' query)
  and `follow_pages` drops a step whose list is no longer shown.
- **HistoryKeyStep: a refresh cuts the search results back to one page**
  (major). `refresh_focusing`'s apply calls `rerun_search` on every applied
  read (the watcher's, staging, a fetch's); the rerun's `land` replaces
  the results with its first page, so rows the user paged to (and the
  selection among them) leave the list (`HistoryKeyStepRerunCut.cfg`,
  exit 12). Fix: a rerun of the same query reads `max(len, HISTORY_PAGE)`
  rows, as `Loads.limit` does for the history (`HistoryKeyStep.cfg`).
  Fixed in its review round: `rerun_search` reads `max(shown, HISTORY_PAGE)`
  rows of the query shown.
- **TakeConfirm: Take replaces edits made before githago first read the
  conflict, with no confirm and no copy** (blocker; rigor review of
  everyday git part 2, second round). `Progress.as_stopped` is "as first
  seen by an applied read", not "as git wrote it": `note_conflicts` hashes
  the file on disk when the read applies. A merge stopped in a terminal
  while githago was closed or the tab hidden (lazy tabs read only the tab
  shown), the user edits `a.txt`, then shows the tab: the first read
  records the edited file's hash, `edited_since` compares equal, and
  Take main's version runs `checkout --ours` and `add` at once; the edits
  are gone and no stash copy was made (`TakeConfirm.cfg`, exit 12 on
  `NoSilentReplace`). Fix: compare the file with the conflict as git
  writes it from the index stages (`git merge-file -p` of stages 1/2/3
  with the same labels and conflict style, or `git checkout -m` into a
  temporary work tree) instead of a remembered hash
  (`TakeConfirmStages.cfg` passes); or, simpler, save a copy to Stashes
  (`git::snapshot`, as Discard does) before every whole-file Take.
  Fixed: `operation::edited_since_stop` compares the file with what git
  makes again from the index stages at the click, and the map and
  `note_conflicts` are gone (which also took the hashing off the engine
  thread); `TakeConfirmStages.cfg` is the code and passes, `TakeConfirm.cfg`
  is kept as the mutation and exits 12.

- **StashStop: an older read clears a stopped stash's banner** (major;
  rigor review of everyday git part 2). `refresh_focusing` clears
  `Progress.stash` on any applied snapshot with no conflicted file, and a
  read started before the Pop can apply after the Pop's callback set it
  (`StashStop.cfg`, exit 12 on `StashBanner`). The banner then says "Files
  in conflict" with no Abort and no stash name until the conflicts are
  resolved; the stash is kept, so nothing is lost. The same older read
  clears `Progress.resolved` (Abort's warning about resolutions). Fix:
  keep the generation started when the flag was set (`Loads.started`)
  and clear only on an applied read with a later generation
  (`StashStopGen.cfg` passes). Fixed in the review round: `Loads.stash_from`.

- **TakeFile: Take on a path no longer in conflict deletes it** (blocker;
  rigor review of everyday git part 2). `operation::take_file` treats "no
  stage for that side" as "that side deleted the file" and runs `git
  rm`; a path resolved since the menu opened has no stage at all, and
  when its resolution equals HEAD `git rm` succeeds and the file is gone
  from the index and work tree (`TakeFile.cfg`, exit 12; shell repro in
  the row). Fix: in `take_file`, read `ls-files -u` once and refuse with
  "f is no longer in conflict" when it lists nothing for the path
  (`TakeFileRecheck.cfg` passes). Fixed in the review round as suggested.

- **FetchLoadsRace: a background fetch can skip its read while two loads
  are in flight, and the older read lands last** (minor; rigor review of
  the performance batch's fix round). Two `refresh` calls start (gen 1, 2);
  gen 2's blocking thread reads the refs before githago's `git fetch`
  moves `origin/main`, gen 1's after; gen 1 lands (shown = new refs); the
  fetch's `fetched` compares equal and starts no read; gen 2 lands (it
  started later, so `Loads` applies it) and shows the old `origin/main`
  and ahead/behind until the next read. Before the batch the read after
  every fetch started last and so landed last. `FetchLoadsRace.cfg` exits
  12. Fix: `fetched` is also true while `loads.in_flight > 0`
  (`FetchLoadsRaceInFlight.cfg` passes). Fixed after the run: `fetched` is also true while a load is in flight.

- **WorkspaceSaveQuit: a quit during the off-thread save could empty
  workspace.json** (major; rigor review of the performance batch, fixed in
  its review round). `Saved::write` now writes `workspace.json.tmp` and
  renames it over (as `Settings::save`); `write_newest` holds one lock per
  process and skips a list older than one already written; the
  `on_app_quit` listener writes the list once more as the app quits (off
  the engine thread, waited for `QUIT_TIMEOUT` at most). `WorkspaceSaveQuit.cfg`
  passes `WholeFile` and `Newest`; the first version (`AsWritten`) and both
  halves of the fix taken away (`NoQuitWrite`, `NotAtomic`) exit 12.
  `workspace::tests::saved_lists_round_trip` checks the rename and that
  an older list never lands over a newer one. The quit write is not run
  by a headless test (tests keep the list in memory).
- **FetchNoReload: a fetch made outside githago was never shown by the
  background fetch** (major; same review, fixed in its review round).
  `git::background_fetch` returns the remote branches and tags after its
  fetch (read as `Snapshot::load` reads them) and `Store::background_fetch`
  reads the repository again when they differ from the shown snapshot's
  (or cannot be read). `FetchNoReload.cfg` passes; the first version
  (`AsWritten`) exits 12. Tests: `git::tests::fetched_refs_compare_with_the_snapshot`,
  and tests/fetch_no_reload.rs now also pushes and fetches in a terminal
  before githago's fetch, which must read again.

- **Discard: a file name was read as a pathspec, so more files were
  thrown away than the confirm named** (major; found in the rigor review
  of the safety batch, fixed after it). `git.rs` now passes the global
  `--literal-pathspecs` before the subcommand on `Discard::run`'s restore
  and clean, `snapshot`'s `add --all --force`, `Op::Stage`, both forms of
  `Op::Unstage`, and `DiffSource::load`'s per-file diffs; a literal `.`
  still means the whole tree. Checked in the follow-up review:
  `git::tests::file_names_are_literal` passes, and in a scratch repository
  `git clean -n -- '*.txt'` lists `*.txt` and `a.txt` while `git
  --literal-pathspecs clean -n -- '*.txt'` lists only `*.txt`. Not
  ordering-sensitive, so no model; all configurations above rerun with the
  same results.

- **Revealing the same row twice did nothing** (minor; fixed in the
  safety batch). `Store.reveal` was a `signal` (equal writes notify no
  one), so a second press on the same ref after scrolling away did not
  scroll the history back. It now holds the commit's id (the selection is
  keyed by id, `SelectionById`) and is `signal_with(None,
  SignalEquals::Never)`.

- **The menu test failed most runs: the leaving dialog's field satisfied
  its wait** (found in the review of the dialog fix; fixed in the next
  round). The leaving card is now hidden from accessibility, takes no
  pointer presses and blurs its fields while its exit plays
  (`PromptInert`). `cargo test --test menu` passed in each rerun of this
  review.

- **PromptClose: a confirmed dialog comes back, and confirms twice**
  (found in the review of the redesign; fixed after it, see `PromptDismiss`). The card's `confirm` used to set
  `Store.prompt` to `None` before `on_confirm`; now it runs `on_confirm`
  and `PromptMotion::close`, which clears the prompt only after a 180 ms
  exit, in a task spawned under repository()'s owner. (1) Confirm "Create
  branch", then ⌘2 within the exit: the task is cancelled, `Store.prompt`
  stays `Some`, and showing the tab again shows the dialog the branch was
  already made from (`PromptCloseAsWritten.cfg`, exit 12 on
  `DismissedGoes`). (2) Confirm twice inside the exit (double click, a
  second Return): the first `git branch` finishes in a few ms, `busy` is
  false again, and the second runs it again: "a branch named ... already
  exists" in the error bar (`PromptCloseAsWrittenTwice.cfg`, exit 12 on
  `ActsOnce`). Fix: clear `Store.prompt` at once and let the layer keep
  the card only for its exit, or a `closing` flag that makes Confirm,
  Cancel and Escape inert plus the task under `Store.owner`
  (`PromptClose.cfg` passes).

- **DiffClose: a diff opened during the close exit is invisible, or is
  closed** (found in the review of the redesign; fixed after it, see `DiffReopen`). `DiffMotion::close`
  plays the pane's exit (it rests at opacity 0) and closes only if the
  same source is still open. Opening another file B during the exit
  keeps the pane mounted (`when` sees Some -> Some), so its entrance never
  replays: the middle pane is blank, the history hidden
  (`DiffCloseAsWrittenFaded.cfg`, exit 12). Pressing the same file A
  again during the exit is a no-op in `Store::open_diff`, then the task
  closes A (`DiffCloseAsWritten.cfg`, exit 12); a tab switch during the
  exit cancels the task and the diff is open again on return. Fix: a
  close generation that `open_diff` bumps (the task checks it), an
  entrance replayed on any open, and the task under `Store.owner`
  (`DiffClose.cfg` passes).

- **StoreRefreshError: Dismiss left a stale window with nothing in flight**
  (found in the review of `090f5cc`, fixed after it). The error bar's
  Dismiss only cleared `error` and `load_error`. After a failed read, the
  window then showed an older snapshot, with no error and no load in
  flight, until something refreshed. Dismiss now clears both errors and
  calls `Store::refresh`. `StoreRefreshError` models it as `Dismiss`;
  `StoreRefreshError.cfg` (`DismissRefreshes = TRUE`, the code) passes,
  `StoreRefreshErrorDismissStale.cfg` (`DismissRefreshes = FALSE`, the code
  before) fails on `ErrorTruthful` (exit 12).

- **StoreRefreshCancel: a cancelled load left `loading` on for good**
  (found and fixed after `db03a20`). The toolbar's Refresh calls
  `Store::refresh` from a handler inside `repository()`, so its task was
  spawned under that view's owner. Showing another tab makes `repository()`
  again and cancelled the task before `Loads::finish` ran, so
  `Loads.in_flight` never came back down and every later load of that
  repository ended with `loading.set(true)`. `Store::refresh` now spawns
  under `Store.owner` (the workspace's root), as `Store::run` does.
  `StoreRefreshCancel.cfg` (`StoreOwner = TRUE`, the code) passes at
  `MaxChanges = 3`; the mutations (`StoreOwner = FALSE`, the code before the
  fix) fail: `StoreRefreshCancelAsWritten.cfg` on `LoadingInFlight` (exit 12),
  `StoreRefreshCancelStuck.cfg` on `OffAfterLastFinish` (exit 13).

- **StoreRefresh: a stale load applied after a newer one** (found at
  `edcef9f`, fixed after `db03a20`). A refresh started and read the
  repository; a commit landed and its refresh read the new state and was
  applied; then the first load finished and was applied too, so the window
  showed the state from before the commit until something refreshed again.
  The first finished load also cleared `loading` while the other still ran.
  `Store::refresh` now takes a generation from `Loads` when a load starts and
  applies a finished load only if no later-started load has been, and sets
  `loading` from the count in flight. `StoreRefresh.cfg` (`Guarded = TRUE`,
  the code) passes at `MaxChanges = 3`; `StoreRefreshUnguarded.cfg`
  (`Guarded = FALSE`, the code before the fix) violates both `ShowsDisk` and
  `LoadingInFlight`.

### SearchSeekOrder (0.1.41)

`SearchSeekOrder.tla` checks that the newest ask wins between a key's step
waiting for a page and a search step (↩ / ⌘G) to a far match. `go_to` now
lets the waiting key step, reveal and stash scroll go, as `select` does.

- `everystate SearchSeekOrder.tla` (StepClears = TRUE, the code): exit 0, 196 distinct states.
- `everystate -config SearchSeekOrderAsWritten.cfg SearchSeekOrder.tla` (StepClears = FALSE, the code before the fix, kept as a mutation): exit 12 on NoLost.

`SearchSeekAsWrittenLoading.cfg` was removed: it no longer assigned
`DropClears` and duplicated `SearchSeekAsWrittenFail.cfg`.

### FileText (0.1.44)

`FileText.tla` was written for the 0.1.43 review with a suggested fix
(`reset_text` bumps `text_read`) that the code did not take. It now models
the code's guard: `Inspect.text_of`, `text_stale()` with `of.is_some()`,
what the body draws as a variable of its own (built again only when `text`
or `text_of` changes value, or the body is made anew), and `keep_line`
taken by the code view only. The 0.1.43 constants `ResetBumps` and
`KeepSame` gave way to `Guard` ("of", "key", "none"), `KeepSame`,
`KeyWakes`, `TakeAny`, `NoGen`.

- `everystate -config FileText.cfg FileText.tla` (the code since 0.1.45, all five): exit 0, 303,062 distinct states.
- `everystate -config FileTextShows.cfg FileText.tla` (0.1.44, `Shows`): exit 12, 16,196 distinct states.
- `everystate -config FileTextAsWritten.cfg FileText.tla` (0.1.43): exit 12 on `OwnFile`.
- `everystate -config FileTextAsWrittenKeyGuard.cfg FileText.tla` (`k.is_some()`): exit 12 on `OwnFile`.
- `everystate -config FileTextAsWrittenPlace.cfg FileText.tla` (0.1.43): exit 12 on `KeepsPlace`.
- `everystate -config FileTextNever.cfg FileText.tla` (Never signal): exit 12 on `KeepsPlace`.
- `everystate -config FileTextTakeAny.cfg FileText.tla` (any build takes `keep_line`): exit 12 on `KeepsLine`.
- `everystate -config FileTextNoGen.cfg FileText.tla` (no read number): exit 12 on `Settles`.

`FileTextAsWrittenSettles.cfg` was removed: it checked that 0.1.43 kept
`Settles`, which `FileText.cfg` now checks on the code. `FileText.cfg`
was the suggested fix and is now the code; `FileTextAsWritten.cfg` and
`FileTextAsWrittenPlace.cfg` keep their names and stand for 0.1.43.
In 0.1.45 the code took the `KeyWakes` fix: `FileText.cfg` sets it and
checks `Shows` too, `FileTextShows.cfg` keeps 0.1.44 as a mutation, and
`FileTextKeyWakes.cfg` was removed (it is now `FileText.cfg`).
