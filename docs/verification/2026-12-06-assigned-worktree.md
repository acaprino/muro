# Reusing an assigned Git worktree

A Codex session ran the Pressroom fixture in a temporary Git repository with a primary checkout and one linked worktree at detached HEAD. The host assigned the linked worktree before the session read the generated `session-context`. The request explicitly asked for isolation and a two-section story brief in the tracked file `brief.md`.

The session completed the `story-brief` map and edited `brief.md` in the assigned worktree. The primary checkout stayed clean. The Git worktree list had the same two paths and HEADs before and after the task. The coordinator saved the completed map under the linked worktree's Git metadata.

Review identified a cleanup instruction that could also cover newly created deliverables. The session read the revised instruction and completed a second map in the assigned worktree. It removed its temporary step-data file and directory. Its new `notice.md` and the earlier edit to `brief.md` were both present after cleanup.

The generated-prompt regression test failed with the previous workspace instruction and passed with the new one. Across the seven host adapters, the umbrella and discovery skills carried the same workspace instruction in both native and coordinated modes. The live run exercised reuse of an existing worktree. Selection of a tool to create a new worktree was checked in the generated text.
