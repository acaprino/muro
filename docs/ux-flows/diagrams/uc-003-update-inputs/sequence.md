# UC-003 Sequence Diagram — Check & Update Project Inputs

```mermaid
sequenceDiagram
    actor User
    participant UI as Workspace UI
    participant Svc as Muro Runtime (IPC)
    participant Git as Upstream Repos
    participant AI as Claude Code (Conditional)

    User->>UI: Click "Check inputs for updates"
    UI->>Svc: GET ipc://project_updates {id}
    Svc->>Git: Check latest release / commit per input
    Git-->>Svc: Upstream tags & hashes
    Svc-->>UI: 200 {digest, inputs: [current|behind|drifted|frozen]}
    UI-->>User: Render inline version badges on Inputs list

    User->>UI: Click "Update N inputs" & Confirm
    UI->>Svc: POST ipc://project_job {id, digest, operation: move_pin, moves}
    Svc->>Git: Diff selected paths at new commit

    alt Selected files unchanged
        Svc->>Svc: Move pin & rebuild .mp locally (Free, No AI)
    else Selected files changed
        Svc->>AI: Re-intake & harmonize delta (bounded budget)
        AI-->>Svc: Updated capabilities & records
        Svc->>Svc: Validate & rebuild .mp
    end

    Svc-->>UI: 200 {job completed}
    UI-->>User: Show persistent handoff ("Sync updated build to harnesses")
```
