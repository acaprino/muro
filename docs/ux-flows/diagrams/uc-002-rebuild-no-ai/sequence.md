# UC-002 Sequence Diagram — Re-export / Rebuild Without AI

```mermaid
sequenceDiagram
    actor User
    participant UI as Projects / Workspace UI
    participant Svc as Muro Runtime (IPC)
    participant CLI as Muro Factory (Python)
    participant Bg as Watcher (main.rs)

    alt From Projects List
        UI->>Svc: IPC projects {}
        Svc-->>UI: ProjectSummary[] {built_with_muro, muro_version, export_harnesses, digest}
        UI-->>User: Show "Exporter update" badge + inline "Rebuild (no AI)" button
    else From Project Workspace
        UI->>Svc: IPC project {id}
        Svc-->>UI: ProjectInfo {built_with_muro, muro_version, export_harnesses, digest}
        UI-->>User: Show header Muro version, warning banner & action bar "Rebuild (no AI)…"
    end

    User->>UI: Click "Rebuild (no AI)" & confirm shared RebuildDialog
    UI->>Svc: IPC rebuild_project {id, digest}
    Svc->>CLI: commit() builds adapters locally (no AI) & stamps project.json.muro_version

    alt Build succeeds
        CLI-->>Svc: Updated .mp saved (patch bumped)
        Svc-->>UI: Job completed -> refresh project info/list
        opt Continuous scan ON & project tracked in Sync
            Bg->>Svc: Detects updated .mp within 4s -> sync_now
        end
    else File changed on disk
        Svc-->>UI: Digest mismatch error notice
    end
```
