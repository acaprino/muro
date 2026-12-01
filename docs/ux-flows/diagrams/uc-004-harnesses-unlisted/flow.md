# UC-004 Flowchart — Harnesses Overlay Inspector & 3-Way Unlisted Rule

```mermaid
graph TD
    Start((Sync Screen)) --> Sync[Sync Screen: Table / Narrow List]
    Sync --> Path{User Choice?}
    Path -->|Click Outline Harness Header| Insp[Harness Inspector Overlay]
    Path -->|Click Add Harness| AddH([Add Harness Dialog])
    Path -->|Unlisted Section Below Table| Unlisted[Installed, Not in Your List]

    AddH --> Sync
    Insp --> InspAct{Action in Overlay?}
    InspAct -->|Sync This Harness| Review[[UC-001 Review & Apply]]
    InspAct -->|Edit Config / Pause / Exclusive| SaveH([Save Target])
    InspAct -->|Click Outside / Escape Dirty| ConfirmDiscard{Discard Edits?}
    ConfirmDiscard -->|Keep Editing| Insp
    ConfirmDiscard -->|Discard| Sync
    InspAct -->|Stop Managing| ConfirmStop{Confirm Stop?}
    ConfirmStop -->|Yes| Sync
    ConfirmStop -->|No| Insp
    SaveH --> Sync

    Unlisted --> UnAct{Unlisted Action?}
    UnAct -->|Add to My List| Adopt([Adopt Installed Plugin])
    UnAct -->|Leave Alone| RuleKeep([exclusive=false, auto_remove=false])
    UnAct -->|Uninstall, Asking First| RuleAsk([exclusive=true, auto_remove=false])
    UnAct -->|Remove Immediately in Realtime| RuleNow([exclusive=true, auto_sync=true, auto_remove=true])
    Adopt --> Sync
    RuleKeep --> Sync
    RuleAsk --> Sync
    RuleNow --> WatchNow([Watcher Triggers Immediate Unlisted Removal])
    WatchNow --> Sync

    classDef screen fill:#e8e8e8,stroke:#999,stroke-width:2px
    classDef decision fill:#fff3cd,stroke:#ffc107,stroke-width:2px
    classDef action fill:#d4edda,stroke:#28a745,stroke-width:1px
    class Sync,Insp,Unlisted screen
    class Path,InspAct,ConfirmDiscard,ConfirmStop,UnAct decision
    class AddH,SaveH,Adopt,RuleKeep,RuleAsk,RuleNow,WatchNow action
```
