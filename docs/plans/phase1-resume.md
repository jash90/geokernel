# Phase 1 gaps: paused state and resume plan

Paused on 2026-12-04 by the owner to save usage limit. Nothing below runs until
the owner resumes it. The goal and end criteria are unchanged:
`goals/phase1-gaps/goal.md` (local, git-excluded).

## State at the pause

- `main` = `8c7bf1a6f` (v1.2.0 released).
- Integration stack: branch `stack-integration` = `09e5fd4a6`, worktree
  `~/.t3/worktrees/geokernel/stack`, 70 commits ahead of `main`, rebased onto
  `8c7bf1a6f` and clean. Backup tag `stack-pre-rebase-212`. Local only, not pushed.
- The lane branches below are local only. Each tip is an unverified
  "Work in progress" commit, except r151l, which has no new work. Briefs are in
  `.claude/briefs/<lane>.md`, and the full history is in
  `.claude/handoffs/round20-lanes.md`.

| Lane | Branch | Tip | Area |
|------|--------|-----|------|
| r151l | `r151l-import-realfiles` | `3604f9ca3` | real-file import parity |
| r151m | `r151m-export` | `5b7d6b1f0` | export (Construction export: 10 rows open) |
| r152h | `r152h-lists-calculus` | `cb1251ea2` | lists and calculus commands |
| r153h | `r153h-geometry-commands` | `fc5a645c2` | geometry commands |
| r153i | `r153i-geometry-drawing` | `45f817c78` | geometry drawing |
| r154g | `r154g-shell` | `49bc0ac1d` | shell (spreadsheet fill-multiple case added) |

- The six Claude lane delegates were cancelled before they made commits. The
  Codex usage limit lasts until 2026-12-10 10:25.
- PR #213 (Open uses the system file chooser, branch `native-open-chooser`)
  is approved by Pullfrog. Its only failing job is `linux x86_64 (eupl)`,
  which fails on snapshot.ubuntu.com 502/503 errors (an Ubuntu outage, not
  the code). That check is not required.
- linux-desktop: lane caches are under `~/gk/targets` (cold lane dirs were
  deleted). The rescue bundles of the deleted fleet worktrees are in
  `/srv/fleet/rescue/wt-20261204`.

## Resume steps (in order)

1. **PR #213.**
   - Check that a snapshot.ubuntu.com URL returns 200.
   - Run `gh run rerun 47317780956 --repo jash90/geokernel --failed`, then
     `~/.local/bin/pr-wait 213` in the background.
   - When it is green, squash-merge the PR, then remove the `native-open`
     worktree and the branch.
2. **Rebase the lanes onto the stack.**
   - For each lane, rebase only its own commits:
     `git rebase --onto stack-integration <old-base> <branch>`.
     The old bases are in the handoff ("WIP committed … (on <sha>)").
   - Then relaunch one delegate per lane, with Claude `claude-opus-5-5` high
     and a worktree. Each brief is `.claude/briefs/<lane>.md` plus this
     instruction: "continue from the WIP tip, verify it first".
   - Run at most 3 lanes at a time to spare the limit.
3. **Integrate.**
   - Merge each finished lane into `stack-integration`.
   - Apply `tools/ggb-harness/build/r164/remove-label-bounds-row.patch`.
   - Wire `draw/locus_label.rs` to the new label bounds.
   - Resolve the known conflicts between r155g and r155f-icons.
   - Run the full gates after each merge.
4. **Audit lane r165** (Forced: rows that may be weak):
   - list text 1024 (r151g/i);
   - Point nested depth 256 (r153d);
   - resource and no-JVM rows (r153e/g);
   - `zoom_to_fit` dependency (r155f);
   - icon texture 512 px (r155h);
   - table of values 201 rows (r156d);
   - Giac 18-variable envelope (r152e);
   - any new Forced: rows from the lanes in step 2.
5. **Land the stack.**
   - Open bottom-up PRs, one feature per PR. Each needs green CI and
     Pullfrog APPROVED; wait with `pr-wait`.
6. **Finish.**
   - Run `gap_counter`. TO FIX categories must be 0.
   - `check_gap_documentation` must pass.
   - Write the final measurement and the `main` SHA into the handoff.
   - Clean up per the autoclean rule: lane worktrees, `~/gk/targets/<lane>`,
     and local lane branches.

## Open offers to the owner (not started)

- Gatekeeper "damaged" app: seal the macOS bundle with a non-deep ad-hoc
  `codesign --force --sign -` in packaging, then release 1.2.1.
- Notarization needs:
  - a Developer ID Installer certificate;
  - the 7 `APPLE_*` repository secrets that `release.yml` uses.
- System choosers for Save As, Insert Image and GIF export.
