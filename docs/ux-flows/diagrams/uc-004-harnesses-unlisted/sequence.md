# UC-004 Sequence Diagram — Overlay Harness Inspector & 3-Way Unlisted Policy

```mermaid
sequenceDiagram
    actor User
    participant UI as Sync UI (OverlayInspector + Unlisted)
    participant Svc as Muro Registry / Runtime
    participant Bg as Watcher (main.rs)

    User->>UI: Click outline harness header (e.g. "Codex" + root path)
    UI-->>User: Float OverlayInspector Sheet on right (table stays stationary)

    alt Sync single harness
        User->>UI: Click "Sync N changes"
        UI->>Svc: IPC plan {target_id}
        Svc-->>UI: Scoped plan
        UI-->>User: Open Review Sheet for this harness
    else Save harness settings
        User->>UI: Edit config / pause / exclusive & Save
        UI->>Svc: IPC save_target {target, revision}
        Svc-->>UI: Updated snapshot
    else Choose "Remove immediately in realtime" in Unlisted
        User->>UI: Select 3rd radio ("Remove immediately in realtime")
        UI->>Svc: IPC save_target {exclusive: true} per harness
        UI->>Svc: IPC settings {auto_sync: true, auto_remove_unlisted: true}
        Svc-->>UI: Updated snapshot (synced with Settings -> Realtime sync)
        Bg->>Svc: Detects auto_remove_unlisted false->true (was_policy) -> sync_now
        Svc-->>Bg: Applies unlisted removals immediately (confirm_removals)
    else Adopt unlisted plugin
        User->>UI: Click "Add to my list"
        UI->>Svc: IPC save_plugin {plugin, adopt, revision}
        Svc-->>UI: Plugin now tracked and protected from removal
    end
```
