# UC-005 Sequence Diagram — Prompt Simulator, Overlay Inspector & Dynamic Settings

```mermaid
sequenceDiagram
    actor User
    participant UI as Projects / Workspace / Settings UI
    participant Svc as Muro Runtime (IPC)

    User->>UI: Open Projects tab
    UI->>Svc: IPC projects {}
    Svc-->>UI: ProjectSummary[] {built_with_muro, muro_version, export_harnesses}
    UI-->>User: Render version, Muro exporter badge & inline Rebuild (no AI)

    User->>UI: Open Project Workspace
    UI->>Svc: IPC project {id}
    Svc-->>UI: ProjectInfo + Decision graph

    alt Live prompt activation test (always-visible PromptSimulatorBar)
        User->>UI: Type prompt above graph & press Enter
        UI->>Svc: IPC simulate {id, task, run}
        Svc-->>UI: Decision {status, steps, reason}
        UI-->>User: Number activated steps on GraphCanvas + clickable step chips
    else Inspect node / example / input
        User->>UI: Click graph node or left-panel item
        UI-->>User: Float OverlayInspector Sheet on right (graph never shifts)
    else Configure Realtime Sync or AI Coding Agent in Settings
        User->>UI: Open Settings -> toggle Continuous scan / 3 categories or pick Coding agent
        UI->>Svc: IPC settings {revision, settings} (or models {harness})
        Svc-->>UI: Updated snapshot (sync-only harnesses blocked with notice)
    end
```
