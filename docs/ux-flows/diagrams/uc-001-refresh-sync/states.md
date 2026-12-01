# UC-001 State Diagram — Continuous Scan, Refresh & Apply Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Watching: Continuous Scan ON (4s poll)
    Watching --> AutoSyncing: Local File Changed or Toggle Turned ON
    AutoSyncing --> Watching: Enabled Categories Applied (Logged)
    AutoSyncing --> NeedsAttention: Source or Harness Error

    Idle --> CheckingAll: Click Check Now
    Watching --> CheckingAll: Click Check Now
    Idle --> CheckingOne: Click Row Refresh Icon
    Watching --> CheckingOne: Click Row Refresh Icon

    CheckingAll --> InSync: 0 Changes, 0 Errors
    CheckingAll --> UpdatesReady: Changes Planned
    CheckingAll --> NeedsAttention: Source or Harness Error
    CheckingOne --> UpdatesReady: Newer Source Found
    CheckingOne --> InSync: Up to Date
    CheckingOne --> NeedsAttention: Resolve Failed

    UpdatesReady --> Reviewing: Click Review or Removals Wait
    UpdatesReady --> Applying: Click Apply All (No Removals)
    Reviewing --> Applying: Confirm Apply
    Reviewing --> UpdatesReady: Cancel

    Applying --> InSync: Apply Succeeded
    Applying --> ApplyError: Harness Refused
    ApplyError --> Reviewing: Fresh Plan Loaded
    NeedsAttention --> CheckingAll: Retry Check Now
```
