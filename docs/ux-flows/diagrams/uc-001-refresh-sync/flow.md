# UC-001 Flowchart — Refresh, Continuous Scan & Update Tracked Plugins

```mermaid
graph TD
    Start((Open Muro)) --> Sync[Sync Screen]
    Sync --> Trigger{Trigger Source?}
    Trigger -->|Check Now| CheckAll([Run Full Check])
    Trigger -->|Row Refresh Icon| CheckOne([Resolve Single Plugin])
    Trigger -->|Continuous Scan 4s / Toggle ON| Watch([Background Watcher sync_now])

    CheckAll --> Eval{Changes Found?}
    CheckOne --> Eval
    Watch --> AutoFilter{Auto-Apply Policy?}

    AutoFilter -->|Enabled Categories| AutoRun([Apply Allowed Ops: Install / Restore / Remove])
    AutoFilter -->|Category Disabled| WaitManual([Leave Pending for Manual Review])
    AutoRun --> LogAct[Record on Activity Log]
    WaitManual --> Sync

    Eval -->|All In Sync| SyncOk>Show In Sync State]
    SyncOk --> Sync
    Eval -->|Errors / Not Built| ShowInline([Show Inline Note + Rebuild Guidance])
    ShowInline -->|Open Project| Workspace[[UC-002 Project Workspace]]
    Eval -->|Changes Ready| Ready[Sync: Apply all N changes]
    Ready --> ApplyChoice{Removals or Review?}
    ApplyChoice -->|Safe Changes Only| ApplyNow([Apply Plan Directly])
    ApplyChoice -->|Removals / Blockers / Review| ReviewSheet[Review & Apply Sheet]
    ReviewSheet -->|Confirm| ApplyNow
    ReviewSheet -->|Cancel| Sync
    ApplyNow --> Sync

    classDef screen fill:#e8e8e8,stroke:#999,stroke-width:2px
    classDef decision fill:#fff3cd,stroke:#ffc107,stroke-width:2px
    classDef action fill:#d4edda,stroke:#28a745,stroke-width:1px
    classDef error fill:#f8d7da,stroke:#dc3545,stroke-width:1px
    class Sync,Ready,ReviewSheet,LogAct screen
    class Trigger,Eval,AutoFilter,ApplyChoice decision
    class CheckAll,CheckOne,Watch,AutoRun,WaitManual,ApplyNow,SyncOk action
    class ShowInline error
```
