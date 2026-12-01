# UC-001 Sequence Diagram — Continuous Scan, Inline Refresh & Apply Sync

```mermaid
sequenceDiagram
    actor User
    participant UI as Muro Desktop UI
    participant Bg as Watcher (main.rs 4s)
    participant Svc as Muro Runtime / Registry
    participant Src as Upstream / Local .mp
    participant Har as Coding Harnesses

    par Continuous Background Scan (auto_sync = true)
        Bg->>Src: Fingerprint tracked .mp & harness folders (watch.rs)
        alt Local change OR any auto-apply toggle turned ON
            Bg->>Svc: sync_now(apply = true)
            Svc->>Src: check + resolve sources
            Svc->>Har: apply filtered by auto_install_update / auto_restore / auto_remove_unlisted
            Har-->>Svc: OK (confirm_removals passed if auto_remove_unlisted = true)
            Svc-->>Bg: Record outcome on Activity
        end
    and Manual Check or Single-Row Refresh
        alt Click "Check now"
            User->>UI: Click "Check now"
            UI->>Svc: IPC check {}
            Svc->>Src: Resolve all tracked plugins
            Svc->>Har: Read installed inventories
            Svc-->>UI: {snapshot, plan, errors}
        else Click inline row refresh
            User->>UI: Click row refresh icon (resolveOne)
            UI->>Svc: IPC resolve_plugin {id} + plan {}
            Svc-->>UI: Updated row + notice
        end
    end

    alt Apply ready changes (no removals)
        User->>UI: Click "Apply all N changes"
        UI->>Svc: IPC apply {plan_id}
        Svc->>Har: Install / update / restore builds
        Har-->>Svc: OK
        Svc-->>UI: Updated snapshot
    else Removals or blockers present
        User->>UI: Click "Review"
        UI-->>User: Open Review Sheet (focus Cancel)
        User->>UI: Confirm (with confirm_removals or skip_removals)
        UI->>Svc: IPC apply {plan_id, ...}
        Svc-->>UI: Updated snapshot
    end
```
